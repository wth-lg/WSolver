//! Batched chance-sampled [CFR](https://proceedings.neurips.cc/paper/2009/hash/00411460f7c92d2124a67ea0f4cb5f85-Abstract.html)
//! with [linear weighting](https://arxiv.org/abs/1809.04040). Each nonempty
//! batch t (one-based) uses one frozen profile. Add t times the batch mean
//! counterfactual regrets and t times each hand's own realization plan.
//! Empty batches consume proposals but advance neither average nor round.
//!
//! The resulting strategy is for inspection or independent evaluation. This
//! routine measures no payoffs or deviation gains for the returned profile.

pub mod chart;
mod condition;
pub mod evaluate;
mod plan;
pub mod six;
mod sweep;

use super::{
    Action, Tree,
    deals::sample::{FULL_RANGE, MAX_BATCH, STREAM_END, Sampler},
};
pub use condition::Posterior;
use plan::Plan;
use rayon::prelude::*;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};
use sweep::{Cell, Lane};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub seed: u64,
    /// First proposal to consume in a fresh training run.
    pub start: u64,
    /// 1–100,000 batches. At most 20 million proposals in total.
    pub batches: u32,
    /// Proposals per batch, 1 through [MAX_BATCH], including collisions.
    pub batch_size: usize,
    /// Private workers, 1–16. Changing this leaves the profile unchanged.
    pub threads: usize,
    /// 1–256 MiB for trainer storage, including worker stacks and output.
    /// Excludes the borrowed tree, caller inputs and system overhead.
    pub max_memory_mb: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            seed: 42,
            start: 0,
            batches: 1_000,
            batch_size: 512,
            threads: 4,
            max_memory_mb: 128,
        }
    }
}

/// Counts of accepted deals at a public decision under the training policies.
/// All actions are traversed, even when played with zero probability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Coverage {
    pub dealt: u32,
    /// Deals with positive opponent reach, including off-policy own actions.
    pub counterfactual: u32,
    /// Deals with positive reach for every player's preceding actions.
    pub reached: u32,
}

#[derive(Debug, PartialEq)]
pub struct Hand {
    /// Native combo index from [Sampler::ranges].
    pub combo: u16,
    /// Real observations with these exact cards. Never includes relabelings.
    pub coverage: Coverage,
    /// True if the policy saw positive opponent reach. With suit sharing,
    /// another combination in the class can supply the observation.
    pub policy_trained: bool,
    /// Own-reach weighted average in action order. An untrained policy
    /// falls back to equal probabilities.
    pub strategy: Vec<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Decision {
    /// Public node index in the supplied tree.
    pub node: usize,
    pub actor: usize,
    pub actions: Vec<Action>,
    /// Every positive combo, even if always blocked by another seat.
    pub hands: Vec<Hand>,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq)]
enum Dealing {
    Ranges,
    FullDeck,
    SharedSuits,
}

impl Dealing {
    fn sampler(self, ranges: &[&str], seed: u64, start: u64) -> Result<Sampler, String> {
        match self {
            Self::Ranges => Sampler::new(ranges, seed, start),
            Self::FullDeck | Self::SharedSuits if ranges.iter().all(|&r| r == FULL_RANGE) => {
                Sampler::uniform(ranges.len(), seed, start)
            }
            Self::FullDeck | Self::SharedSuits => {
                Err("The full-deck training ranges have changed.".into())
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Report {
    // Binds evaluation to this training run, including terminal contributions.
    identity: u64,
    dealing: Dealing,
    pub seed: u64,
    /// Original inputs in seat order. Keep the supplied tree with this report.
    pub ranges: Vec<String>,
    /// Consumed interval including collisions. The end is the next unused index.
    pub proposals: Range<u64>,
    pub batch_size: usize,
    pub accepted: u32,
    pub collisions: u32,
    /// Number of nonempty updates. Zero means an entirely untrained profile.
    pub iterations: u32,
    pub empty_batches: u32,
    pub decisions: Vec<Decision>,
}

impl Report {
    /// Look up an actor combo, including uniform fallbacks, on this tree.
    pub fn hand(&self, node: usize, combo: u16) -> Option<&Hand> {
        self.decision(node)?.hands.iter().find(|h| h.combo == combo)
    }

    fn decision(&self, node: usize) -> Option<&Decision> {
        let i = self
            .decisions
            .binary_search_by_key(&node, |d| d.node)
            .ok()?;
        Some(&self.decisions[i])
    }

    /// True when a single shuffled deck supplies all hands and the board.
    pub fn uses_full_deck(&self) -> bool {
        self.dealing != Dealing::Ranges
    }

    /// True if regret matching pooled suit-equivalent starting hands.
    pub fn shares_suits(&self) -> bool {
        self.dealing == Dealing::SharedSuits
    }

    fn sampler_at(&self, start: u64) -> Result<Sampler, String> {
        let ranges: Vec<_> = self.ranges.iter().map(String::as_str).collect();
        self.dealing.sampler(&ranges, self.seed, start)
    }

    /// Continue on the original stream without reusing training proposals.
    pub fn next_sampler(&self) -> Result<Sampler, String> {
        self.sampler_at(self.proposals.end)
    }
}

/// Train with every hand equally likely at every seat. Deal without
/// replacement so each proposal trains once. The limits and CFR updates
/// are those of [solve], with a different sequence for the same seed.
pub fn solve_uniform(
    tree: &Tree,
    o: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    let ranges = &[FULL_RANGE; super::MAX_SEATS][..tree.seats];
    train(tree, ranges, Dealing::FullDeck, o, cancel)
}

/// Like [solve_uniform], with one strategy per starting hand class
/// at each decision. Requires a complete deck and no betting after
/// preflop. The input type excludes fixed boards and suit-specific ranges.
///
/// Relabeling *all* private and public suits together preserves every
/// showdown, blocker and payoff. With a shared policy it also preserves
/// every action probability. An explicit average over 24 permutations
/// would add each sampled regret to every member of its class divided
/// by the class size. Dropping that fixed positive factor preserves
/// regret matching. Physical deal counts still advance just once.
pub fn solve_symmetric(
    tree: &Tree,
    o: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    let ranges = &[FULL_RANGE; super::MAX_SEATS][..tree.seats];
    train(tree, ranges, Dealing::SharedSuits, o, cancel)
}

/// Train all seats simultaneously. A cancellation returns `Ok(None)`, never a
/// partial profile. Even a run with no compatible deals reports the consumed
/// interval, with zero iterations and uniform fallback rows. The work estimate
/// assumes every proposal succeeds and caps training at two billion units.
pub fn solve(
    tree: &Tree,
    ranges: &[&str],
    o: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    train(tree, ranges, Dealing::Ranges, o, cancel)
}

impl Options {
    fn validate(self) -> Result<u64, String> {
        if !(1..=16).contains(&self.threads)
            || !(1..=100_000).contains(&self.batches)
            || !(1..=MAX_BATCH).contains(&self.batch_size)
            || !(1..=256).contains(&self.max_memory_mb)
        {
            return Err(format!(
                "Use 1–16 workers, 1–100000 batches of 1–{MAX_BATCH} proposals and 1–256 MiB."
            ));
        }
        let attempts = u64::from(self.batches) * self.batch_size as u64;
        if attempts > 20_000_000 {
            return Err("Use at most 20000000 proposals per run.".into());
        }
        if self.start > STREAM_END - attempts {
            return Err(format!(
                "Training would exceed the proposal limit of {STREAM_END}."
            ));
        }

        Ok(attempts)
    }
}
fn train(
    tree: &Tree,
    ranges: &[&str],
    dealing: Dealing,
    o: Options,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let attempts = o.validate()?;
    if tree.root().bets().len() != ranges.len() {
        return Err("Supply one range per seat in the betting tree.".into());
    }
    if tree.root().actor().is_none() {
        return Err("Forced posts already closed betting. There are no decisions to train.".into());
    }

    let mut sampler = dealing.sampler(ranges, o.seed, o.start)?;
    let plan = Plan::new(tree, sampler.ranges(), plan::Task::Train(o, dealing))?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(o.threads)
        .stack_size(plan::STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let mut cells = vec![Cell::default(); plan.cells];
    let mut lanes: Vec<_> = (0..plan.lanes).map(|_| Lane::new(&plan)).collect();
    let mut iterations = 0;
    let mut accepted = 0;
    for _ in 0..o.batches {
        let Some(batch) = sampler.next_batch(o.batch_size, &pool, cancel)? else {
            return Ok(None);
        };
        let deals = batch.deals;
        if deals.is_empty() {
            continue;
        }
        iterations += 1;
        accepted += deals.len() as u32;
        let t = f64::from(iterations);
        Cell::freeze(&plan.branches, &mut cells, t);
        // Fixed boundaries and lane-order reduction, independent of scheduling.
        let done = pool.install(|| {
            lanes.par_iter_mut().enumerate().all(|(i, lane)| {
                let cut = |j| deals.len() * j / plan.lanes;
                lane.visit(&plan, &cells, &deals[cut(i)..cut(i + 1)], cancel)
            })
        });
        if !done || cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let scale = t / deals.len() as f64;
        for lane in &lanes {
            for (cell, delta) in cells.iter_mut().zip(&lane.delta) {
                cell.regret += scale * delta;
            }
        }
    }
    let Some(decisions) = plan.report(sampler.ranges(), &cells, &lanes, cancel) else {
        return Ok(None);
    };
    let mut report = Report {
        identity: 0,
        dealing,
        seed: o.seed,
        ranges: ranges.iter().map(|s| s.to_string()).collect(),
        proposals: o.start..sampler.position(),
        batch_size: o.batch_size,
        accepted,
        collisions: attempts as u32 - accepted,
        iterations,
        empty_batches: o.batches - iterations,
        decisions,
    };
    report.identity = report.identity_for(tree);
    Ok(Some(report))
}

#[test]
fn hidden_hands_share_one_reply_and_blocked_hands_stay_uniform() {
    use super::{Game, Menu};
    let tree = Tree::new(
        &Game {
            stacks: vec![10, 10],
            button: 0,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: vec![Menu {
                to: vec![],
                all_in: true,
            }],
            allow_limps: false,
        },
        5,
    )
    .unwrap();
    let run = |threads| {
        let options = Options {
            batches: 2,
            threads,
            ..Default::default()
        };
        solve(
            &tree,
            &["AcAh,7c2d,KcKh", "KcKs"],
            options,
            &AtomicBool::new(false),
        )
        .unwrap()
        .unwrap()
    };
    let report = run(1);
    assert_eq!(report, run(8));
    let blocked = report.decisions[0]
        .hands
        .iter()
        .find(|h| h.coverage.dealt == 0)
        .unwrap();
    assert_eq!(blocked.strategy, [0.5, 0.5]);
    let reply = &report.decisions[1];
    assert_eq!(reply.hands.len(), 1);
    let kings = &reply.hands[0];
    assert_eq!(kings.coverage.dealt, report.accepted);
    // The first policy calls half the time and the second always calls
    // against the pooled shoves. Linear weights give (0.5 + 2) / 3.
    assert_eq!(kings.strategy, [1. / 6., 5. / 6.]);
}
