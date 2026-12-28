//! Heads-up PLO4 high on the river. OOP acts first. A check lets IP check
//! back or bet. Either bet ends in fold or call. No raises or rake.
//!
//! One iteration updates OOP then IP against the new OOP policy.
//! [solve] starts uniformly and uses a variant of Brown and Sandholm's
//! discounted CFR. At round t >= 1
//! it multiplies old positive regrets by t^1.5 / (t^1.5 + 1), all other
//! regrets by 1/2, then adds counterfactual regrets and matches positives.
//! It discounts old strategy sums by (t / (t + 1))^2 before adding each
//! pre-update policy weighted by that player's own reach.
//! [solve_with_schedule] also accepts the update rules used by the
//! multi-street trainer while keeping this river tree and stopping rule.
//!
//! Every 32 rounds and at the cap, each player best responds to the other's
//! average strategy. The reported gap is half NashConv as a percentage of
//! the starting pot. It measures only this tree and these ranges.

mod train;

use super::{Combo, best_five, mask, parse_range};
use crate::Stop;
pub use crate::postflop::update::Schedule;
use chop_solver::cards::{Card, parse_board};
use rayon::prelude::*;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use train::{Choice, Discount};

#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    pub board: &'a str,
    /// OOP, then IP. Explicit four-card combos with optional frequencies.
    pub ranges: [&'a str; 2],
    pub pot: f64,
    /// Effective stack behind in the same chip units as the pot.
    pub stack: f64,
    /// One to three fractions in (0, 1]. Sizes that coincide after capping merge.
    pub bet_fractions: &'a [f64],
    /// Force OOP to check, leaving only the IP betting decision and OOP reply.
    pub ip_only: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub threads: usize,
    pub max_iterations: u32,
    pub target_pct: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 2,
            max_iterations: 10_000,
            target_pct: 0.01,
        }
    }
}

/// Optional controls for one river calculation. Cancellation discards
/// progress. A time limit instead returns a measured average strategy.
#[derive(Clone, Copy, Debug, Default)]
pub struct Control<'a> {
    /// None keeps the original [solve] update.
    pub schedule: Option<Schedule>,
    /// Soft budget including preparation. Finish at least one round.
    pub time_limit: Option<Duration>,
    /// Set once to discard an obsolete request.
    pub cancel: Option<&'a AtomicBool>,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    /// Fully completed pairs of alternating seat updates.
    pub iterations: u32,
    /// Only present on rounds where both best responses were measured.
    pub exploitability_pct: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Check,
    Bet(f64),
    Fold,
    Call(f64),
}

#[derive(Debug)]
pub struct Row {
    pub hand: Combo,
    /// Joint probability of this hand and public history over legal deals.
    pub reach: f64,
    /// Average frequencies in node action order.
    pub strategy: Vec<f64>,
    /// Conditional chip payoff from the start of the river for each action,
    /// continuing with the average strategy. Folding returns zero.
    pub ev: Vec<f64>,
}

#[derive(Debug)]
pub struct Node {
    /// 0 is OOP and 1 is IP.
    pub player: usize,
    pub line: Vec<Action>,
    pub actions: Vec<Action>,
    pub combos: Vec<Row>,
}

#[derive(Debug)]
pub struct Solution {
    pub nodes: Vec<Node>,
    pub matchups: usize,
    pub iterations: u32,
    pub stopped: Stop,
    /// Chip payoffs in OOP, IP order. They sum to the starting pot.
    pub ev: [f64; 2],
    pub best_response_ev: [f64; 2],
    /// Individual gains as percentages of the starting pot.
    pub gain_pct: [f64; 2],
    /// Mean of the individual gains.
    pub exploitability_pct: f64,
}

struct Pair {
    index: u16,
    sign: i8,
    mass: f64,
}

struct Hand {
    combo: Combo,
    prior: f64,
    pairs: Vec<Pair>,
    open: Choice<4>,
    reply: [Choice<2>; 3],
}

#[derive(Default)]
struct Values {
    open_mass: f64,
    open: [f64; 4],
    reply_mass: [f64; 3],
    call: [f64; 3],
    ev: f64,
    best: f64,
}

const CHECK_EVERY: u32 = 32;

fn sizes(spot: Spot<'_>) -> Result<Vec<f64>, String> {
    if !(spot.pot.is_normal()
        && spot.pot > 0.
        && spot.pot <= f64::MAX / 4.
        && spot.stack.is_finite()
        && spot.stack > 0.)
    {
        return Err("expected a positive finite pot and stack in chip units".into());
    }
    if !(1..=3).contains(&spot.bet_fractions.len()) {
        return Err("expected one to three pot fractions".into());
    }
    let mut bets = Vec::new();
    for &f in spot.bet_fractions {
        if !(f > 0. && f <= 1.) {
            return Err("bet fractions must be positive and at most one pot".into());
        }
        let amount = (spot.pot * f).min(spot.stack);
        if !(amount / spot.pot).is_normal() {
            return Err("bet too small relative to the pot".into());
        }
        bets.push(amount);
    }
    bets.sort_by(f64::total_cmp);
    bets.dedup();
    Ok(bets)
}

fn ranked(text: &str, board: &[Card]) -> Result<Vec<(Combo, u64, u32)>, String> {
    let dead = mask(board);
    let mut hands = parse_range(text)?;
    hands.retain(|h| mask(&h.cards) & dead == 0);
    if hands.len() > 1024 {
        return Err("limit is 1024 combos per seat after board blockers".into());
    }
    hands
        .into_iter()
        .map(|h| Ok((h, mask(&h.cards), best_five(board, h.cards)?.rank)))
        .collect()
}

fn prepare(
    spot: Spot<'_>,
    sizes: usize,
    iterations: u32,
) -> Result<([Vec<Hand>; 2], usize), String> {
    let [a, b] = spot.ranges;
    if spot.board.len() + a.len() + b.len() > crate::MAX_INPUT_BYTES {
        return Err("river input exceeds 1 MiB".into());
    }
    let board = parse_board(spot.board)?;
    if board.len() != 5 {
        return Err("expected five river board cards".into());
    }
    let left = ranked(a, &board)?;
    let right = ranked(b, &board)?;
    let candidates = left.len() * right.len();
    if candidates > 65_536 {
        return Err("limit is 65536 candidate pairs".into());
    }
    let sweeps = iterations + iterations.div_ceil(CHECK_EVERY);
    let work = 2 * candidates as u64 * sizes as u64 * u64::from(sweeps);
    if work > 200_000_000 {
        return Err(format!(
            "need up to {work} pair-size visits, limit is 200000000"
        ));
    }
    let mut oop: Vec<_> = left
        .iter()
        .map(|h| Hand::new(h.0, if spot.ip_only { 0 } else { sizes }))
        .collect();
    let mut ip: Vec<_> = right.iter().map(|h| Hand::new(h.0, sizes)).collect();
    let mut total = 0.;
    let mut count = 0;
    for (i, &(a, ma, ra)) in left.iter().enumerate() {
        for (j, &(b, mb, rb)) in right.iter().enumerate() {
            if ma & mb != 0 {
                continue;
            }
            let mass = a.weight * b.weight;
            if !mass.is_normal() {
                return Err("combined hand weight too small".into());
            }
            let sign = ra.cmp(&rb) as i8;
            oop[i].pairs.push(Pair {
                index: j as u16,
                sign,
                mass,
            });
            ip[j].pairs.push(Pair {
                index: i as u16,
                sign: -sign,
                mass,
            });
            total += mass;
            count += 1;
        }
    }
    if count == 0 {
        return Err("no legal pair of hands on this board".into());
    }
    // Condition on the acting hand before multiplying by action probabilities.
    // Its prior cancels in regret matching and conditional action EVs. Applying
    // it inside those calculations can underflow for rare hands.
    for hand in oop.iter_mut().chain(&mut ip) {
        let mass: f64 = hand.pairs.iter().map(|pair| pair.mass).sum();
        hand.prior = mass / total;
        for pair in &mut hand.pairs {
            pair.mass /= mass;
        }
    }
    Ok(([oop, ip], count))
}

fn nodes(
    hands: &[Vec<Hand>; 2],
    values: &[Vec<Values>; 2],
    amounts: &[f64],
    pot: f64,
) -> Vec<Node> {
    use Action::*;
    let mut result = Vec::new();
    for player in 0..2 {
        let line = if player == 0 { vec![] } else { vec![Check] };
        let n = hands[player][0].open.len;
        let mut actions = vec![Check];
        actions.extend(amounts[..n - 1].iter().copied().map(Bet));
        let mut combos = Vec::new();
        for (h, v) in hands[player].iter().zip(&values[player]) {
            if v.open_mass > 0. {
                combos.push(Row {
                    hand: h.combo,
                    reach: h.prior * v.open_mass,
                    strategy: h.open.policy(true)[..n].to_vec(),
                    ev: v.open[..n].iter().map(|x| x / v.open_mass * pot).collect(),
                });
            }
        }
        result.push(Node {
            player,
            line: line.clone(),
            actions,
            combos,
        });
        let defender = 1 - player;
        for (i, &amount) in amounts[..n - 1].iter().enumerate() {
            let mut path = line.clone();
            path.push(Bet(amount));
            let mut combos = Vec::new();
            for (h, v) in hands[defender].iter().zip(&values[defender]) {
                let own = if defender == 0 {
                    h.open.policy(true)[0]
                } else {
                    1.
                };
                let mass = v.reply_mass[i];
                if mass > 0. {
                    combos.push(Row {
                        hand: h.combo,
                        reach: h.prior * mass * own,
                        strategy: h.reply[i].policy(true).to_vec(),
                        ev: vec![0., v.call[i] / mass * pot],
                    });
                }
            }
            result.push(Node {
                player: defender,
                line: path,
                actions: vec![Fold, Call(amount)],
                combos,
            });
        }
    }
    result
}

/// Solve synchronously in a private pool of 1 to 64 workers. Limits are
/// 1024 board-compatible combos per side, 65536 candidate pairs and 100000
/// rounds. At most 200 million pair-size visits summed across
/// both seats, all bet sizes, training rounds and gap checks.
pub fn solve(spot: Spot<'_>, options: Options) -> Result<Solution, String> {
    run(spot, options, None)
}

/// Train with the indicated full-precision regret and averaging rule.
/// The original [solve] discounts at round t. [Schedule::Dcfr] instead
/// scales prior regrets and strategy sums using the t − 1 completed rounds.
/// For HS schedules the planned horizon is always `options.max_iterations`.
/// All methods keep the same alternating updates and resource limits.
pub fn solve_with_schedule(
    spot: Spot<'_>,
    options: Options,
    schedule: Schedule,
) -> Result<Solution, String> {
    run(spot, options, Some(schedule))
}

fn run(spot: Spot<'_>, options: Options, schedule: Option<Schedule>) -> Result<Solution, String> {
    let control = Control {
        schedule,
        ..Control::default()
    };
    solve_controlled(spot, options, control, |_| {})?.ok_or_else(|| "River solve cancelled".into())
}

/// Report one update per completed round in the solver's private pool.
/// Return None when cancelled. A soft deadline triggers an immediate gap
/// check. The target and round limit take precedence over the deadline.
pub fn solve_controlled(
    spot: Spot<'_>,
    options: Options,
    control: Control<'_>,
    mut report: impl FnMut(Progress) + Send,
) -> Result<Option<Solution>, String> {
    let start = Instant::now();
    let never = AtomicBool::new(false);
    let cancel = control.cancel.unwrap_or(&never);
    let cancelled = || cancel.load(Ordering::Relaxed);
    if cancelled() {
        return Ok(None);
    }
    if !(1..=100_000).contains(&options.max_iterations)
        || !(0.0..=100.).contains(&options.target_pct)
    {
        return Err("expected 1 to 100000 iterations and a target percentage in [0, 100]".into());
    }
    let amounts = sizes(spot)?;
    let bets: Vec<_> = amounts.iter().map(|x| x / spot.pot).collect();
    let (mut hands, matchups) = prepare(spot, bets.len(), options.max_iterations)?;
    let mut values = hands
        .each_ref()
        .map(|side| side.iter().map(|_| Values::default()).collect::<Vec<_>>());
    let pool = crate::pool(options.threads, &mut None)?;
    pool.install(|| {
        let mut iterations = 0;
        loop {
            if cancelled() {
                return Ok(None);
            }
            iterations += 1;
            let discount = Discount::at(iterations, options.max_iterations, control.schedule)?;
            let [oop, ip] = &mut hands;
            let advance = |side: &mut [Hand], opponents: &[Hand], first: bool| {
                let update = |h: &mut Hand| h.update(opponents, &bets, first, discount);
                if matchups >= 4096 && options.threads > 1 {
                    side.par_iter_mut().for_each(update);
                } else {
                    side.iter_mut().for_each(update);
                }
            };
            advance(oop, ip, true);
            if cancelled() {
                return Ok(None);
            }
            advance(ip, oop, false);
            if cancelled() {
                return Ok(None);
            }
            let expired = control.time_limit.is_some_and(|d| start.elapsed() >= d);
            if !expired
                && !iterations.is_multiple_of(CHECK_EVERY)
                && iterations != options.max_iterations
            {
                report(Progress {
                    iterations,
                    exploitability_pct: None,
                });
                continue;
            }
            let mut ev = [0.; 2];
            let mut best = [0.; 2];
            for seat in 0..2 {
                for (v, h) in values[seat].iter_mut().zip(&hands[seat]) {
                    *v = h.values(&hands[1 - seat], &bets, seat == 0, true);
                    ev[seat] += h.prior * v.ev;
                    best[seat] += h.prior * v.best;
                }
            }
            let gain_pct = [0, 1].map(|i| (best[i] - ev[i]).max(0.) * 100.);
            let exploitability_pct = (gain_pct[0] + gain_pct[1]) / 2.;
            report(Progress {
                iterations,
                exploitability_pct: Some(exploitability_pct),
            });
            if cancelled() {
                return Ok(None);
            }
            let stopped = if exploitability_pct <= options.target_pct {
                Stop::Target
            } else if iterations == options.max_iterations {
                Stop::Iterations
            } else if expired {
                Stop::Deadline
            } else {
                continue;
            };
            let solution = Solution {
                nodes: nodes(&hands, &values, &amounts, spot.pot),
                iterations,
                stopped,
                matchups,
                exploitability_pct,
                gain_pct,
                ev: ev.map(|x| x * spot.pot),
                best_response_ev: best.map(|x| x * spot.pot),
            };
            return Ok((!cancelled()).then_some(solution));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polarized_pot_bet() {
        let result = solve(
            Spot {
                board: "KcTd7h4s2c",
                ranges: ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"],
                pot: 100.,
                stack: 150.,
                bet_fractions: &[1.],
                ip_only: true,
            },
            Options::default(),
        )
        .unwrap();
        assert_eq!(result.stopped, Stop::Target);
        assert!(result.exploitability_pct <= 0.01);
        let hands = &result.nodes[1].combos;
        assert!((hands[0].strategy[1] - 0.5).abs() < 0.01);
        assert!(hands[1].strategy[1] > 0.99);
        let catcher = &result.nodes[2].combos[0];
        assert!((catcher.strategy[1] - 0.5).abs() < 0.01);
        assert!(catcher.ev[1].abs() < 1.);
        assert!((result.ev[0] - 25.).abs() < 0.1);
        assert!((result.ev[0] + result.ev[1] - 100.).abs() < 1e-10);
    }

    #[test]
    fn capped_bets_and_card_removal_at_the_first_average() {
        let result = solve(
            Spot {
                board: "KcTd7h4s2c",
                ranges: ["QhQdJh3s:0.5,KdKh5c5d,KcKs4h9d", "KhKs9h8d,QcJs9s8c"],
                pot: 100.,
                stack: 60.,
                bet_fractions: &[0.75, 1.],
                ip_only: false,
            },
            Options {
                max_iterations: 1,
                ..Options::default()
            },
        )
        .unwrap();
        // The three legal deals have mass 1/4, 1/4 and 1/2. Against
        // uniform play the queens face an equal mix of value and air.
        assert_eq!(result.stopped, Stop::Iterations);
        assert_eq!(result.matchups, 3);
        assert_eq!(result.nodes[0].actions, [Action::Check, Action::Bet(60.)]);
        let queens = &result.nodes[3].combos[0];
        assert_eq!(queens.reach, 0.125);
        assert_eq!(queens.ev, [0., 50.]);
        assert!((result.ev[0] - 83.125).abs() < 1e-10);
        assert!((result.best_response_ev[0] - 102.5).abs() < 1e-10);
        assert!((result.best_response_ev[1] - 43.75).abs() < 1e-10);
    }
}
