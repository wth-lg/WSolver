//! Simultaneous [discounted CFR](https://arxiv.org/abs/1809.04040) on a
//! restricted preflop tree. All calls and checks that close betting run out
//! the board without further bets, even with stacks behind. No rake.
//!
//! The policy is frozen for a sweep of all seats. At round t starting at 1,
//! discount previous positive regrets by t^1.5 / (1 + t^1.5), others by 1/2,
//! then add counterfactual regrets. Discount previous strategy sums by
//! (t / (t + 1))^3 before adding this policy times the player's own reach.
//! Regret matching starts uniform and falls back to uniform without positives.
//!
//! Values are expected net ticks from starting stacks, including forced posts.
//! Mean unilateral gain against the reported average profile is half NashConv
//! heads-up. In multiplayer this is a diagnostic with no convergence guarantee.

mod plan;
mod sweep;

use super::{Action, Tree, deals::Table};
use plan::Plan;
use std::sync::atomic::{AtomicBool, Ordering};
use sweep::{Cell, Flow, Job};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Private workers, 1 to 16.
    pub threads: usize,
    /// 1 to 100,000 complete simultaneous sweeps.
    pub max_iterations: u32,
    /// Optional upper bound on mean gain in ticks. Check every 32 rounds and at the cap.
    pub target_ticks: Option<f64>,
    /// Additional storage budget (1–256 MiB), including payoff cache, scratch,
    /// worker stacks and reports. Excludes borrowed inputs and system overhead.
    pub max_memory_mb: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            threads: 4,
            max_iterations: 2_000,
            target_ticks: Some(0.001),
            max_memory_mb: 128,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Target,
    Iterations,
    /// Forced posts already closed betting.
    Terminal,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Seat {
    pub ev: f64,
    pub best_response_ev: f64,
    pub gain: f64,
}

#[derive(Debug, PartialEq)]
pub struct Hand {
    /// Native Hold'em combo index.
    pub combo: u16,
    /// Probability of this player's previous actions given the hand.
    pub own_reach: f64,
    /// Chance and all other players' actions, excluding this player's actions.
    pub counterfactual_reach: f64,
    /// Average frequencies in decision action order.
    pub strategy: Vec<f64>,
    /// Conditional net ticks for taking each action and resuming average
    /// play. None when there is no compatible opponent reach.
    pub action_ev: Option<Vec<f64>>,
}

impl Hand {
    /// Joint probability of this private hand and public history.
    pub fn reach(&self) -> f64 {
        self.own_reach * self.counterfactual_reach
    }
}

#[derive(Debug, PartialEq)]
pub struct Decision {
    /// Index in the supplied tree. Replay a public history to get this index.
    pub node: usize,
    pub actor: usize,
    pub actions: Vec<Action>,
    pub hands: Vec<Hand>,
}

#[derive(Debug, PartialEq)]
pub struct Report {
    pub iterations: u32,
    pub stopped: Stop,
    pub seats: Vec<Seat>,
    pub mean_gain: f64,
    pub decisions: Vec<Decision>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unavailable {
    NotDecision,
    /// Combo absent from the acting range or blocked in every deal.
    NoCompatibleDeal,
    ZeroReach,
}

impl Report {
    /// Look up a reachable hand by tree index and native combo index.
    /// The full decision list also retains rows with zero joint reach.
    pub fn hand(&self, node: usize, combo: u16) -> Result<&Hand, Unavailable> {
        let i = self
            .decisions
            .binary_search_by_key(&node, |d| d.node)
            .map_err(|_| Unavailable::NotDecision)?;
        let hands = &self.decisions[i].hands;
        let h = hands
            .binary_search_by_key(&combo, |h| h.combo)
            .map_err(|_| Unavailable::NoCompatibleDeal)?;
        if hands[h].reach() == 0. {
            return Err(Unavailable::ZeroReach);
        }
        Ok(&hands[h])
    }
}

/// Train synchronously on prebuilt, seat-aligned inputs. Cancellation returns
/// `Ok(None)` without issuing a report for an incomplete sweep. The work cap
/// is 500 million estimated visits across settlement and all requested
/// sweeps, including measurements. Narrow the menus or ranges if rejected.
pub fn solve(
    tree: &Tree,
    table: &Table,
    options: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let shape = plan::check(tree, table, options)?;
    let lanes = shape.lanes;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(options.threads)
        .stack_size(plan::STACK)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(pool.install(|| {
        let (plan, mut jobs) = Plan::new(tree, table, shape, cancel)?;
        let mut policy = vec![0.; jobs.iter().map(|job| job.cells.len()).sum()];
        let mut scratch = vec![vec![Flow::default(); tree.node_count()]; lanes];
        let mut iterations = 0;
        loop {
            if !plan.branches.is_empty() {
                iterations += 1;
                plan.sweep(
                    &mut jobs,
                    &mut policy,
                    &mut scratch,
                    Some(iterations),
                    cancel,
                )?;
                if iterations < options.max_iterations
                    && (options.target_ticks.is_none() || iterations % 32 != 0)
                {
                    continue;
                }
            }
            plan.sweep(&mut jobs, &mut policy, &mut scratch, None, cancel)?;
            let mut seats = vec![Seat::default(); table.seats()];
            for job in &jobs {
                let p = &mut seats[job.seat];
                p.ev += job.value.ev;
                p.best_response_ev += job.value.best_response_ev;
                p.gain += job.value.gain;
            }
            let mean_gain = seats.iter().map(|p| p.gain).sum::<f64>() / seats.len() as f64;
            let stopped = if iterations == 0 {
                Stop::Terminal
            } else if options
                .target_ticks
                .is_some_and(|target| mean_gain <= target)
            {
                Stop::Target
            } else if iterations == options.max_iterations {
                Stop::Iterations
            } else {
                continue;
            };
            let decisions = plan.report(tree, &jobs, &policy, cancel)?;
            return Some(Report {
                iterations,
                stopped,
                seats,
                mean_gain,
                decisions,
            });
        }
    }))
}
