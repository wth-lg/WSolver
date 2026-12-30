//! Choose one unilateral deviation per seat on a fit interval, freeze those
//! actions, then score against the original opponents on a disjoint interval.
//! Public actions are integrated exactly for each sampled private deal and board.
//! A signed change can be negative. It measures only the selected deviation.

mod fit;
mod profile;
mod score;
pub(super) use fit::Fit;
pub(super) use score::Scoring;

use super::{Action, Coverage, Plan, Report, STREAM_END, Sampler, Tree, plan};
use crate::table::{MAX_SEATS, deals::sample::Sample};
use rayon::ThreadPool;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

pub(super) const BLOCK: usize = 4096;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Proposals for selecting each seat's actions, including collisions.
    pub fit: u32,
    /// Additional proposals for scoring. Both intervals together allow 20 million.
    pub test: u32,
    /// Private workers, 1–16.
    pub threads: usize,
    /// Additional storage in MiB, 1–256, excluding borrowed inputs and system overhead.
    pub max_memory_mb: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            fit: 32_768,
            test: 131_072,
            threads: 4,
            max_memory_mb: 128,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Interval {
    /// Half-open range including every rejected proposal.
    pub proposals: Range<u64>,
    pub accepted: u32,
}

#[derive(Debug, PartialEq)]
pub struct Choice {
    pub node: usize,
    pub actor: usize,
    pub combo: u16,
    pub training: Coverage,
    /// Fit deals with this combo and positive reach from all other seats.
    pub fit_samples: u32,
    /// For a class-constrained fit, total observations across all members
    /// of this hand's starting class. Repeated on each member, never summed.
    pub class_samples: Option<u32>,
    /// None keeps the training mix because no fit deal reached this
    /// response row (class when grouped, physical combo otherwise).
    pub action: Option<Action>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub ticks: f64,
    /// Sample SD divided by sqrt(test.accepted), absent below two deals.
    /// Assumes independent deals and fixed policies. Covers test sampling
    /// variability only, excluding uncertainty in training and selection.
    pub standard_error: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Seat {
    pub baseline: Estimate,
    /// Only this seat switches to its selected policy.
    pub deviation: Estimate,
    /// Mean and standard error of within-deal differences in net ticks.
    pub change: Estimate,
}

#[derive(Debug, PartialEq)]
pub struct Evaluation {
    pub seed: u64,
    pub fit: Interval,
    pub test: Interval,
    /// In public node order, then acting range order.
    pub choices: Vec<Choice>,
    /// Seat order. No comparison if either interval has no accepted deals.
    pub seats: Option<Vec<Seat>>,
}

impl Options {
    pub(super) fn validate(self, after: u64) -> Result<(), String> {
        let options = self;
        let attempts = u64::from(options.fit) + u64::from(options.test);
        if options.fit == 0
            || options.test == 0
            || attempts > 20_000_000
            || !(1..=16).contains(&options.threads)
            || !(1..=256).contains(&options.max_memory_mb)
        {
            return Err("Use positive fit and test counts totaling at most 20000000 proposals, 1–16 workers and 1–256 MiB.".into());
        }
        if after > STREAM_END - attempts {
            return Err("Insufficient proposals after training for both intervals.".into());
        }

        Ok(())
    }
}

impl Report {
    /// Evaluate a trained profile synchronously on its original tree. Fit begins
    /// at the first unused proposal. Rerunning replays these same intervals.
    /// Cancellation discards the entire evaluation.
    pub fn evaluate(
        &self,
        tree: &Tree,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Evaluation>, String> {
        self.evaluate_response(tree, options, cancel, false)
    }
    /// As [Self::evaluate], fitting one candidate action per starting hand
    /// class, even when the training strategy distinguished exact suits.
    /// Opponents and the held-out score still use the original cards. Only
    /// for full-deck training. Measures a candidate, never the best-response gap.
    pub fn evaluate_by_class(
        &self,
        tree: &Tree,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Evaluation>, String> {
        self.evaluate_response(tree, options, cancel, true)
    }

    fn evaluate_response(
        &self,
        tree: &Tree,
        options: Options,
        cancel: &AtomicBool,
        shared: bool,
    ) -> Result<Option<Evaluation>, String> {
        if shared && !self.uses_full_deck() {
            return Err("Fit by class requires full-deck training.".into());
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        options.validate(self.proposals.end)?;
        if self.iterations == 0
            || self.accepted == 0
            || self.ranges.len() != tree.root().bets().len()
        {
            return Err("Evaluation requires observed training deals and the same seats.".into());
        }
        let mut source = self.next_sampler()?;
        let plan = Plan::new(tree, source.ranges(), plan::Task::Evaluate(options, shared))?;
        self.validate(&plan, source.ranges())?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(options.threads)
            .stack_size(plan::STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut fit_data = Fit::new(&plan, source.ranges().iter().map(Vec::len));
        let Some(fit) = draw(&mut source, options.fit, &pool, cancel, |deals| {
            fit_data.add(&plan, self, deals, cancel)
        })?
        else {
            return Ok(None);
        };
        let Some(choices) = fit_data.select(&plan, self, cancel) else {
            return Ok(None);
        };
        let mut scoring = Scoring::new(&plan);
        let Some(test) = draw(&mut source, options.test, &pool, cancel, |deals| {
            scoring.add(
                &plan,
                self,
                |i, row| {
                    let action = choices[row].action?;
                    Some(
                        self.decisions[i]
                            .actions
                            .iter()
                            .position(|&a| a == action)
                            .unwrap(),
                    )
                },
                deals,
                cancel,
            )
        })?
        else {
            return Ok(None);
        };
        let seats = (fit.accepted > 0 && test.accepted > 0).then(|| scoring.finish(test.accepted));
        Ok(Some(Evaluation {
            seed: self.seed,
            fit,
            test,
            choices,
            seats,
        }))
    }
}

// Both storage formats use the same counterfactual fit and paired score.
// Lookup is by public decision index and the acting player's private row.
pub(super) trait Frozen: Sync {
    // Specialize the reach loop when the game fixes the number of seats.
    const FIXED_SEATS: Option<usize> = None;
    // At a later public decision the entire prefix is fixed for everyone.
    // None leaves the original unit reach in place.
    fn root_weight(&self, _hands: &[usize]) -> Option<f64> {
        None
    }
    fn strategy(&self, decision: usize, hand: usize) -> &[f64];
    fn settlements(
        &self,
        plan: &Plan,
        deal: &Sample,
    ) -> impl Iterator<Item = (usize, [i64; MAX_SEATS])>;
}
impl Frozen for Report {
    fn strategy(&self, decision: usize, hand: usize) -> &[f64] {
        &self.decisions[decision].hands[hand].strategy
    }
    // Both phases use the same integer settlement, including odd chips and
    // short calls. The plan and sampler have matching seat counts.
    fn settlements(
        &self,
        plan: &Plan,
        deal: &Sample,
    ) -> impl Iterator<Item = (usize, [i64; MAX_SEATS])> {
        plan.leaves.iter().map(move |&leaf| {
            let node = plan.tree.node(leaf).unwrap();
            (
                leaf,
                node.settle(deal.ranks())
                    .expect("validated leaf and deal")
                    .net,
            )
        })
    }
}

pub(super) fn draw(
    source: &mut Sampler,
    count: u32,
    pool: &ThreadPool,
    cancel: &AtomicBool,
    mut consume: impl FnMut(&[Sample]) -> bool + Send,
) -> Result<Option<Interval>, String> {
    let start = source.position();
    let end = start + u64::from(count);
    let mut accepted = 0;
    while source.position() < end {
        let count = (end - source.position()).min(BLOCK as u64) as usize;
        let Some(batch) = source.next_batch(count, pool, cancel)? else {
            return Ok(None);
        };
        accepted += batch.deals.len() as u32;
        if !batch.deals.is_empty() && !pool.install(|| consume(batch.deals)) {
            return Ok(None);
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
    }
    Ok(Some(Interval {
        proposals: start..end,
        accepted,
    }))
}

#[test]
fn changing_test_length_preserves_the_fitted_reply() {
    use crate::table::{Game, Menu, sampled};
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
    let cancel = AtomicBool::new(false);
    let training = sampled::Options {
        batches: 1,
        ..Default::default()
    };
    let r = sampled::solve(&tree, &["AcAh,7c2d", "KcKs"], training, &cancel)
        .unwrap()
        .unwrap();
    let run = |test, threads| {
        r.evaluate(
            &tree,
            Options {
                fit: 4096,
                test,
                threads,
                ..Default::default()
            },
            &cancel,
        )
        .unwrap()
        .unwrap()
    };
    let one = run(1, 1);
    let many = run(8192, 8);
    assert_eq!(one.fit.proposals.start, r.proposals.end);
    assert_eq!(one.fit.proposals.end, many.test.proposals.start);
    assert_eq!(one.choices, many.choices);
    // Against the combined uniform shoves, kings call regardless of which
    // button hand and runout were sampled.
    assert_eq!(many.choices.len(), 3);
    assert_eq!(many.choices[2].action, Some(Action::Call));
    assert_eq!(one.seats.unwrap()[1].change.standard_error, None);
    assert_eq!(many, run(8192, 1));
}
