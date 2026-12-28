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

mod direct;
mod plan;
pub use plan::{Plan, Traversal, plan};
mod train;
mod wide;

use super::{Combo, mask, range, ranks, sweep};
use crate::Stop;
pub use crate::postflop::update::Schedule;
use chop_solver::cards::{Card, parse_board};
use direct::Direct;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use train::{Choice, Discount};
use wide::Wide;

#[derive(Clone, Copy, Debug)]
pub struct Spot<'a> {
    pub board: &'a str,
    /// OOP, then IP. List four-card combos with optional frequencies
    /// or use one uniform pattern per seat, e.g. 10♣8♣A♠*.
    /// The same limits apply after completing the pattern.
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
    pub board: [Card; 5],
    /// Both starting ranges after board removal, including hands
    /// that block every opponent. Decision rows omit those hands.
    pub hands: [Vec<Combo>; 2],
    /// Listed hands excluded by the board in seat order.
    pub blocked: Vec<Combo>,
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

struct Hand {
    combo: Combo,
    prior: f64,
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

struct Deal {
    board: [Card; 5],
    hands: [Vec<Combo>; 2],
    blocked: Vec<Combo>,
}

fn prepare(spot: Spot<'_>) -> Result<Deal, String> {
    let [a, b] = spot.ranges;
    if spot.board.len() + a.len() + b.len() > crate::MAX_INPUT_BYTES {
        return Err("river input exceeds 1 MiB".into());
    }
    let board: [Card; 5] = parse_board(&range::cards(spot.board))?
        .try_into()
        .map_err(|_| "expected five river board cards")?;
    let dead = mask(&board);
    let mut blocked = Vec::new();
    let left = range::live(a, dead, &mut blocked).map_err(|e| format!("OOP hands · {e}"))?;
    let right = range::live(b, dead, &mut blocked).map_err(|e| format!("IP hands · {e}"))?;
    if left.is_empty() || right.is_empty() {
        return Err("no legal pair of hands on this board".into());
    }
    Ok(Deal {
        board,
        hands: [left, right],
        blocked,
    })
}

fn nodes(
    hands: &[Vec<Hand>; 2],
    values: &[Vec<Values>; 2],
    amounts: &[f64],
    pot: f64,
    stop: &AtomicBool,
) -> Option<Vec<Node>> {
    use Action::*;
    let mut result = Vec::new();
    for player in 0..2 {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let line = if player == 0 { vec![] } else { vec![Check] };
        let n = hands[player][0].open.len;
        let mut actions = vec![Check];
        actions.extend(amounts[..n - 1].iter().copied().map(Bet));
        let mut combos = Vec::with_capacity(hands[player].len());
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
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let mut path = line.clone();
            path.push(Bet(amount));
            let mut combos = Vec::with_capacity(hands[defender].len());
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
    Some(result)
}

/// Solve synchronously in a private pool of 1 to 64 workers. Limits are
/// up to 178365 live hands per side and 100000 rounds, subject to [plan].
/// Small inputs allow 200 million pair-size visits. Larger inputs have
/// a two billion hand-action budget across seat passes and gap checks.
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
    let mut deal = prepare(spot)?;
    let plan = deal.plan(bets.len(), spot.ip_only, options.max_iterations);
    if options.max_iterations > plan.max_iterations {
        return Err(format!(
            "Choose at most {} rounds for these ranges and bet sizes, or narrow a range.",
            plan.max_iterations
        ));
    }
    let wide = plan.traversal == Traversal::Sweep;
    let pool = crate::pool(options.threads, &mut None)?;
    pool.install(|| {
        if cancelled() {
            return Ok(None);
        }
        for (text, side) in spot.ranges.into_iter().zip(&mut deal.hands) {
            if text.contains('*') {
                side.sort_unstable_by_key(|h| h.cards);
            }
        }
        let mut ranked = ranks::both(&deal.board, deal.hands.each_ref().map(Vec::as_slice));
        if wide {
            let [left, right] = &mut ranked;
            rayon::join(|| sweep::sort(left), || sweep::sort(right));
        }
        let mut hands = [0, 1].map(|seat| {
            let sizes = if seat == 0 && spot.ip_only {
                0
            } else {
                bets.len()
            };
            ranked[seat]
                .iter()
                .map(|r| Hand::new(r.hand, sizes))
                .collect::<Vec<_>>()
        });
        enum Engine {
            Direct(Direct),
            Wide(Wide),
        }
        let (mut engine, matchups) = if wide {
            let Some(w) = Wide::new(&mut hands, ranked, cancel)? else {
                return Ok(None);
            };
            let count = w.matchups;
            (Engine::Wide(w), count)
        } else {
            let d = Direct::new(&mut hands, ranked)?;
            let count = d.matchups;
            (Engine::Direct(d), count)
        };
        let mut evaluate =
            |seat: usize, hands: &[Vec<Hand>; 2], average: bool, out: &mut [Values]| {
                match &mut engine {
                    Engine::Direct(d) => {
                        d.evaluate(seat, hands, &bets, average, out);
                        true
                    }
                    Engine::Wide(w) => w
                        .evaluate(seat, hands, &bets, average, out, cancel)
                        .is_some(),
                }
            };
        let mut values = hands
            .each_ref()
            .map(|side| side.iter().map(|_| Values::default()).collect::<Vec<_>>());
        let mut iterations = 0;
        loop {
            if cancelled() {
                return Ok(None);
            }
            iterations += 1;
            let discount = Discount::at(iterations, options.max_iterations, control.schedule)?;
            for seat in 0..2 {
                if !evaluate(seat, &hands, false, &mut values[seat]) {
                    return Ok(None);
                }
                for (h, v) in hands[seat].iter_mut().zip(&values[seat]) {
                    h.update(v, bets.len(), seat == 0, discount);
                }
                if cancelled() {
                    return Ok(None);
                }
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
                if !evaluate(seat, &hands, true, &mut values[seat]) {
                    return Ok(None);
                }
                for (v, h) in values[seat].iter().zip(&hands[seat]) {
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
            drop(engine);
            let Some(nodes) = nodes(&hands, &values, &amounts, spot.pot, cancel) else {
                return Ok(None);
            };
            let solution = Solution {
                board: deal.board,
                hands: deal.hands,
                blocked: deal.blocked,
                nodes,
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
