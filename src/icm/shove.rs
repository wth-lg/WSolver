//! Preflop shove or fold, then call or fold. Only these two seats receive
//! cards. Other stacks affect prizes but supply neither dead chips nor ranges.
//! All values are changes from before posting. ICM with idle seats can be
//! general-sum. Measured unilateral gains describe this profile only.

mod bounty;
pub use bounty::BountyReport;

use chop_solver::{
    equity::{BOARDS, combo_index, equities},
    range::{Combo, parse_range},
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub enum Utility<'a> {
    Chips,
    /// Prizes in finish order, using [super::calculate] conventions.
    Icm(&'a [f64]),
}

#[derive(Debug, Clone, Copy)]
pub struct Spot<'a> {
    /// Starting stacks including posts.
    pub stacks: &'a [f64],
    /// Zero-based seat indices, shover then caller. All pairs use this order.
    pub active: [usize; 2],
    /// Nonnegative, each strictly below the smaller active stack.
    pub posts: [f64; 2],
    /// Weighted Hold'em ranges, at most 64 KiB each.
    pub ranges: [&'a str; 2],
    pub utility: Utility<'a>,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// 1 to 100,000 complete rounds.
    pub iterations: u32,
    /// Positive, at most 60 seconds.
    pub time: Duration,
    /// Stop when neither player can improve by more than this many chips
    /// or prize units per legal deal.
    pub target: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            iterations: 1000,
            time: Duration::from_secs(5),
            target: 0.,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    Target,
    Iterations,
    Time,
    Cancelled,
}

#[derive(Debug)]
pub struct Hand {
    pub combo: Combo,
    /// Probability per legal deal of this hand reaching this decision.
    pub reach: f64,
    /// Average probability of shoving or calling, conditional on reaching it.
    pub frequency: f64,
    /// Conditional [fold, shove or call] values. None for unreachable hands.
    pub ev: Option<[f64; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Chips,
    Prize,
}

#[derive(Debug)]
pub struct Report {
    /// Applies to all EVs, gains and the gap.
    pub units: Units,
    pub shove: Vec<Hand>,
    pub call: Vec<Hand>,
    /// Expected changes per legal deal, including the opening fold.
    pub ev: [f64; 2],
    /// Best-response improvements against the same average policies.
    pub gain: [f64; 2],
    /// Larger of the two gains.
    pub gap: f64,
    pub stop: Stop,
    pub iterations: u32,
    pub elapsed: Duration,
}

struct Prices {
    fold: [f64; 2],
    steal: [f64; 2],
    win: [f64; 2],
    loss: [f64; 2],
    scale: f64,
    check_units: bool,
}

impl Prices {
    fn units(&self, value: f64, mass: f64) -> Result<f64, String> {
        let amount = value / mass * self.scale;
        // A positive gain rounded to zero would incorrectly meet a zero target.
        if self.check_units && value != 0. && !amount.is_normal() {
            return Err("bounty result is out of range in prize units".into());
        }
        Ok(amount)
    }
}

impl Spot<'_> {
    fn risk(&self) -> Result<f64, String> {
        let [a, b] = self.active;
        if a == b || a >= self.stacks.len() || b >= self.stacks.len() {
            return Err("select two distinct active seats".into());
        }
        let risk = self.stacks[a].min(self.stacks[b]);
        if self.posts.iter().any(|&p| !(p >= 0. && p < risk)) {
            return Err("posts must be nonnegative and below the smaller active stack".into());
        }
        Ok(risk)
    }

    fn prices(&self) -> Result<Prices, String> {
        let risk = self.risk()?;
        let [a, b] = self.active;
        let prizes = match self.utility {
            Utility::Chips => &[1.][..],
            Utility::Icm(p) => p,
        };
        let field = super::calculate(self.stacks, prizes)?;
        // Normalize before multiplying by board counts or range weights.
        // With only a first-place premium, every transfer is linear in chips.
        let floor = field.payouts[self.stacks.len() - 1];
        let linear = field.payouts[1] == floor;
        let scale = match self.utility {
            Utility::Chips => risk,
            Utility::Icm(_) if linear => {
                risk / self.stacks.iter().sum::<f64>() * (prizes[0] - field.payouts[1])
            }
            Utility::Icm(_) => prizes[0],
        };
        let transfer = |chips: f64| -> Result<[f64; 2], String> {
            if chips == 0. || prizes[0] == floor {
                return Ok([0.; 2]);
            }
            if linear {
                let amount = chips / risk;
                if !amount.is_normal() || !(amount * scale).is_normal() {
                    return Err("transfer is too small to price reliably".into());
                }
                return Ok([amount, -amount]);
            }
            let mut stacks = self.stacks.to_vec();
            stacks[a] += chips;
            stacks[b] -= chips;
            let after = super::evaluate(&stacks, &field.payouts)?;
            let mut delta = [0.; 2];
            for (i, seat) in self.active.into_iter().enumerate() {
                let before = field.players[seat].expected_prize;
                let prize = after[seat].expected_prize;
                let change = prize - before;
                if !change.is_normal() || change.abs() <= 1e-12 * before.max(prize) {
                    return Err("prize change is too small to price reliably".into());
                }
                delta[i] = change / scale;
            }
            Ok(delta)
        };
        Ok(Prices {
            fold: transfer(-self.posts[0])?,
            steal: transfer(self.posts[1])?,
            win: transfer(risk)?,
            loss: transfer(-risk)?,
            scale,
            check_units: false,
        })
    }
}

#[derive(Default)]
struct Deal {
    mass: f64,
    /// Both showdown deltas multiplied by the joint prior.
    show: [f64; 2],
}

fn deals(open: &[Combo], reply: &[Combo], price: &Prices) -> Result<Vec<Deal>, String> {
    if open.is_empty() || reply.is_empty() {
        return Err("both ranges need positive weight".into());
    }
    let table = equities();
    let mut pairs = Vec::with_capacity(open.len() * reply.len());
    for h in open {
        let i = combo_index(h.cards[0], h.cards[1]);
        for g in reply {
            let j = combo_index(g.cards[0], g.cards[1]);
            let Some(wins) = table.wins(i, j) else {
                pairs.push(Deal::default());
                continue;
            };
            let losses = table.wins(j, i).expect("disjoint cards in either order");
            let mass = f64::from(h.weight) * f64::from(g.weight);
            // The remaining BOARDS - wins - losses are ties. Both stacks
            // return to their starting sizes, so both prize deltas are zero.
            let show = std::array::from_fn(|k| {
                mass * (f64::from(wins) * price.win[k] + f64::from(losses) * price.loss[k])
                    / f64::from(BOARDS)
            });
            pairs.push(Deal { mass, show });
        }
    }
    if pairs.iter().all(|p| p.mass == 0.) {
        return Err("ranges have no compatible deals".into());
    }
    Ok(pairs)
}

#[derive(Clone, Copy, Default)]
struct Value {
    reach: f64,
    play: f64,
}

// Counterfactual sums over hidden cards, one value per private hand.
fn shove_values(pairs: &[Deal], call: &[f64], steal: f64, out: &mut [Value]) {
    for (v, row) in out.iter_mut().zip(pairs.chunks_exact(call.len())) {
        v.play = row
            .iter()
            .zip(call)
            .map(|(d, &p)| (1. - p) * steal * d.mass + p * d.show[0])
            .sum();
    }
}

fn call_values(pairs: &[Deal], shove: &[f64], out: &mut [Value]) {
    out.fill(Value::default());
    for (row, &p) in pairs.chunks_exact(out.len()).zip(shove) {
        for (d, v) in row.iter().zip(&mut *out) {
            v.reach += p * d.mass;
            v.play += p * d.show[1];
        }
    }
}

struct Policy {
    current: Vec<f64>,
    average: Vec<f64>,
    regret: Vec<[f64; 2]>,
    values: Vec<Value>,
}

impl Policy {
    fn new(n: usize) -> Self {
        Self {
            current: vec![0.5; n],
            average: vec![0.5; n],
            regret: vec![[0.; 2]; n],
            values: vec![Value::default(); n],
        }
    }

    fn update(&mut self, fold: f64, positive: f64, weight: f64) {
        for (i, &Value { reach, play }) in self.values.iter().enumerate() {
            let p = self.current[i];
            // Each seat acts only once. Its own prior is constant across
            // rounds, so the opponent's reach never weights the average.
            self.average[i] += weight * (p - self.average[i]);
            let diff = play - reach * fold;
            let r = &mut self.regret[i];
            for x in &mut *r {
                *x *= if *x > 0. { positive } else { 0.5 };
            }
            r[0] -= p * diff;
            r[1] += (1. - p) * diff;
            let sum = r[0].max(0.) + r[1].max(0.);
            self.current[i] = if sum > 0. { r[1].max(0.) / sum } else { 0.5 };
        }
    }

    fn measure(&self, fold: f64) -> (f64, f64) {
        let mut ev = 0.;
        let mut gain = 0.;
        for (v, &p) in self.values.iter().zip(&self.average) {
            let passive = v.reach * fold;
            ev += (1. - p) * passive + p * v.play;
            gain += (1. - p) * (v.play - passive).max(0.) + p * (passive - v.play).max(0.);
        }
        (ev, gain)
    }

    fn report(
        &self,
        combos: &[Combo],
        fold: f64,
        mass: f64,
        prices: &Prices,
    ) -> Result<Vec<Hand>, String> {
        combos
            .iter()
            .enumerate()
            .map(|(i, &combo)| {
                let v = self.values[i];
                Ok(Hand {
                    combo,
                    reach: v.reach / mass,
                    frequency: self.average[i],
                    ev: if v.reach > 0. {
                        Some([fold * prices.scale, prices.units(v.play, v.reach)?])
                    } else {
                        None
                    },
                })
            })
            .collect()
    }
}

/// Alternating DCFR (1.5, 0, 3). Checks both gains every 32 rounds and
/// on exit. Time and cancellation are cooperative at round boundaries,
/// including setup time. A stop before training reports uniform policies.
/// At most 1326² deals (24 bytes each), plus linear buffers and the shared
/// preflop table. No sampling or allocations during training.
pub fn solve(spot: Spot<'_>, limits: Limits, cancel: &AtomicBool) -> Result<Report, String> {
    train(spot, limits, cancel, || spot.prices()).map(|(report, _)| report)
}

fn train(
    spot: Spot<'_>,
    limits: Limits,
    cancel: &AtomicBool,
    prices: impl FnOnce() -> Result<Prices, String>,
) -> Result<(Report, Prices), String> {
    let start = Instant::now();
    if !(1..=100_000).contains(&limits.iterations)
        || limits.time.is_zero()
        || limits.time > Duration::from_secs(60)
        || !limits.target.is_finite()
        || limits.target < 0.
    {
        return Err(
            "expected 1 to 100000 rounds, (0, 60] seconds and a finite nonnegative target".into(),
        );
    }
    if spot.ranges.iter().any(|r| r.len() > 65536) {
        return Err("each range is limited to 65536 bytes".into());
    }
    let prices = prices()?;
    let open = parse_range(spot.ranges[0], &[])?;
    let reply = parse_range(spot.ranges[1], &[])?;
    let pairs = deals(&open, &reply, &prices)?;
    let mut shove = Policy::new(open.len());
    let mut call = Policy::new(reply.len());
    for (v, row) in shove.values.iter_mut().zip(pairs.chunks_exact(reply.len())) {
        v.reach = row.iter().map(|d| d.mass).sum();
    }
    let mass = shove.values.iter().map(|v| v.reach).sum::<f64>();
    // DCFR discounts the accumulated policy sum and its weight equally.
    let mut total_weight = 0.;
    let mut t = 0u32;
    loop {
        let stop = if cancel.load(Ordering::Relaxed) {
            Some(Stop::Cancelled)
        } else if start.elapsed() >= limits.time {
            Some(Stop::Time)
        } else {
            None
        };
        let finished = stop.is_some() || t == limits.iterations;
        if finished || (t > 0 && t.is_multiple_of(32)) {
            shove_values(&pairs, &call.average, prices.steal[0], &mut shove.values);
            call_values(&pairs, &shove.average, &mut call.values);
            let (a, ga) = shove.measure(prices.fold[0]);
            let (b, gb) = call.measure(prices.steal[1]);
            let units = |x: f64| prices.units(x, mass);
            let gain = [units(ga)?, units(gb)?];
            let gap = gain[0].max(gain[1]);
            if finished || gap <= limits.target {
                let folded: f64 = shove
                    .values
                    .iter()
                    .zip(&shove.average)
                    .map(|(v, &p)| v.reach * (1. - p))
                    .sum();
                let report = Report {
                    units: match spot.utility {
                        Utility::Chips => Units::Chips,
                        Utility::Icm(_) => Units::Prize,
                    },
                    shove: shove.report(&open, prices.fold[0], mass, &prices)?,
                    call: call.report(&reply, prices.steal[1], mass, &prices)?,
                    ev: [units(a)?, units(b + folded * prices.fold[1])?],
                    gain,
                    gap,
                    stop: stop.unwrap_or(if gap <= limits.target {
                        Stop::Target
                    } else {
                        Stop::Iterations
                    }),
                    iterations: t,
                    elapsed: start.elapsed(),
                };
                return Ok((report, prices));
            }
        }
        t += 1;
        let round = f64::from(t);
        let positive = 1. / (1. + round.powf(-1.5));
        total_weight = total_weight * (round / (round + 1.)).powi(3) + 1.;
        shove_values(&pairs, &call.current, prices.steal[0], &mut shove.values);
        shove.update(prices.fold[0], positive, 1. / total_weight);
        call_values(&pairs, &shove.current, &mut call.values);
        call.update(prices.steal[1], positive, 1. / total_weight);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPOT: Spot<'static> = Spot {
        stacks: &[12., 10., 10.],
        active: [0, 1],
        posts: [0.5, 1.],
        ranges: ["AsAh:1e-32,KdKs", "KdKc:1e-32"],
        utility: Utility::Chips,
    };

    #[test]
    fn uniform_round_prices_the_only_legal_deal_and_both_deviations() {
        let limits = Limits {
            iterations: 1,
            ..Limits::default()
        };
        let r = solve(SPOT, limits, &AtomicBool::new(false)).unwrap();
        assert_eq!(r.stop, Stop::Iterations);
        let aa = r.shove.iter().find(|h| h.reach == 1.).unwrap();
        assert!(r.shove.iter().any(|h| h.reach == 0. && h.ev.is_none()));
        assert_eq!(r.call[0].reach, 0.5);
        // AsAh beats KdKc on 1,388,072 boards and loses on 317,694.
        let show = 10. * (1_388_072. - 317_694.) / 1_712_304.;
        let shove = 0.5 * (1. + show);
        assert_eq!(aa.ev.unwrap()[0], -0.5);
        assert!((aa.ev.unwrap()[1] - shove).abs() < 1e-12);
        assert!((r.call[0].ev.unwrap()[1] + show).abs() < 1e-12);
        assert!((r.ev[0] - show / 4.).abs() < 1e-12);
        assert!((r.ev[0] + r.ev[1]).abs() < 1e-12);
        assert!((r.gain[0] - 0.5 * (shove + 0.5)).abs() < 1e-12);
        assert!((r.gain[1] - 0.25 * (show - 1.)).abs() < 1e-12);
    }

    #[test]
    fn tied_boards_preserve_the_entire_prize_distribution() {
        let spot = Spot {
            stacks: &[10.; 3],
            ranges: ["AcKc", "AsKs"],
            utility: Utility::Icm(&[60., 40.]),
            ..SPOT
        };
        let r = solve(spot, Limits::default(), &AtomicBool::new(true)).unwrap();
        assert_eq!(r.stop, Stop::Cancelled);
        assert_eq!(r.iterations, 0);
        // Each wins 122,556 boards. A win gains 20 and a bust loses 100/3.
        let call = 122_556. * (20. - 100. / 3.) / 1_712_304.;
        assert!((r.call[0].ev.unwrap()[1] - call).abs() < 1e-12);
        let flat = Spot {
            utility: Utility::Icm(&[5.; 3]),
            ..spot
        };
        let r = solve(flat, Limits::default(), &AtomicBool::new(false)).unwrap();
        assert_eq!(r.ev, [0.; 2]);
        assert_eq!(r.gain, [0.; 2]);
        assert_eq!(r.stop, Stop::Target);
    }
}
