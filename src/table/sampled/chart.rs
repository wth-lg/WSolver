//! Held-out prices for one public preflop decision in the sampled check-down game.
//! Each action is forced here on the same hidden deals. All later choices use
//! the frozen policy, including subsequent decisions by the original actor.
//! No optimization, rake, postflop betting or conditioning on a future board.

mod practice;
mod stats;

pub use practice::Calls;

use super::{Action, Coverage, Plan, Report, STREAM_END, Tree, evaluate, plan};
use crate::table::{MAX_RAISES, MAX_SEATS, MAX_SIZES, Node, deals::sample::Sample};
use rayon::prelude::*;
pub(in crate::table) use stats::Accumulator;
use std::sync::atomic::{AtomicBool, Ordering};

const ACTIONS: usize = MAX_SIZES + 3; // fold, passive action, sizes, all-in
const DEPTH: usize = MAX_SEATS * (MAX_RAISES + 1);
const CLASSES: usize = 169;

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Proposals to reserve after training. Set to fit + test to avoid
    /// reusing either interval of [Report::evaluate].
    pub skip: u64,
    /// Attempts including collisions, 1 through 20 million.
    pub proposals: u32,
    /// Private workers, 1–16. Reduction always follows proposal order.
    pub threads: usize,
    /// Additional storage in MiB, 1–256. Includes output and worker stacks,
    /// excludes borrowed inputs, allocator and system overhead.
    pub max_memory_mb: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            skip: 0,
            proposals: 65_536,
            threads: 4,
            max_memory_mb: 128,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Chart {
    pub seed: u64,
    /// Half-open proposal interval and number of disjoint deals accepted.
    pub interval: evaluate::Interval,
    pub node: usize,
    pub actor: usize,
    /// Column order for every mix and action value.
    pub actions: Vec<Action>,
    /// Positive input combos in the same order as the training decision.
    pub combos: Vec<Combo>,
    /// Row-major from AA to 22, suited above the diagonal. Empty cells stay present.
    pub classes: Vec<Row>,
    /// All accepted deals. Line probability is total.weight / interval.accepted
    /// when the latter is positive.
    pub total: Row,
}

#[derive(Debug, PartialEq)]
pub struct Combo {
    /// Native combo index, also the key for [Report::hand].
    pub combo: u16,
    /// Index into [Chart::classes].
    pub class: usize,
    pub row: Row,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    /// Zero means outside the actor's input range.
    pub combos: usize,
    /// Number of input combos with positive counterfactual training coverage.
    pub trained: usize,
    /// Training counts at this decision, summed over the row's combos.
    /// Inspect individual combos to distinguish unobserved cards (dealt = 0)
    /// from cards seen only with zero opponent reach (counterfactual = 0).
    pub training: Coverage,
    /// Accepted chart deals with these cards, before public action weighting.
    /// Zero cannot distinguish a blocked combo from a sampling miss.
    pub dealt: u32,
    /// Deals with positive probability for the full preceding line.
    pub reached: u32,
    /// Sum of line probabilities. Divide by dealt for reach given this row.
    pub weight: f64,
    /// Absent when unseen or off path (dealt > 0 but reached == 0).
    pub conditional: Option<Conditional>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Conditional {
    /// Fraction of total line weight, including deals using fallback policies.
    pub share: f64,
    /// (sum w)^2 / sum(w^2) for the preceding line probabilities w.
    pub effective_samples: f64,
    /// Positive-weight deals using zero-counterfactual training rows.
    /// Counts can overlap. A suffix counts if any forced move can reach
    /// a fallback through subsequent positive-probability actions.
    pub prefix_fallback: u32,
    pub actor_fallback: u32,
    pub suffix_fallback: u32,
    /// Fraction of this row's line weight with none of the above fallbacks.
    pub supported_share: f64,
    /// Reach-weighted actor frequencies. Absent if any reached actor
    /// combo has only the uniform fallback. Never renormalizes a subset.
    pub mix: Option<Vec<f64>>,
    /// Net ticks from before posting, averaged over all reached deals,
    /// including any fallback play flagged above. These describe the frozen
    /// model. Do not grade rows with fallback or inadequate sampling support.
    pub values: Vec<Estimate>,
    differences: Vec<Estimate>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub ticks: f64,
    /// Ratio standard error assuming independent deals and fixed policies.
    /// For n positive-weight deals, the estimated variance of the mean is
    /// `n/(n-1) * sum(w² (x - ticks)²) / sum(w)²`. Absent below two deals.
    /// This approximation can be unreliable at low effective sample sizes.
    /// It excludes training uncertainty, model error and selection across actions.
    pub standard_error: Option<f64>,
}

impl Options {
    pub(super) fn start(self, after: u64) -> Result<u64, String> {
        if !(1..=20_000_000).contains(&self.proposals)
            || !(1..=16).contains(&self.threads)
            || !(1..=256).contains(&self.max_memory_mb)
        {
            return Err("Use 1–20000000 proposals, 1–16 workers and 1–256 MiB.".into());
        }
        let start = after
            .checked_add(self.skip)
            .filter(|&i| i <= STREAM_END - u64::from(self.proposals))
            .ok_or("Not enough proposals left for this offset and chart.")?;
        Ok(start)
    }
}

// One hidden deal prices all choices. Reduce in stream order so worker
// scheduling cannot change a close comparison.
pub(super) fn measure(
    sampler: &mut super::Sampler,
    proposals: u32,
    pool: &rayon::ThreadPool,
    cancel: &AtomicBool,
    price: impl Fn(&Sample) -> Option<Outcome> + Sync + Send,
    mut include: impl FnMut(&Outcome) + Send,
) -> Result<Option<evaluate::Interval>, String> {
    let mut outcomes = vec![None; evaluate::BLOCK];
    let mut underflow = false;
    let interval = evaluate::draw(sampler, proposals, pool, cancel, |deals| {
        let out = &mut outcomes[..deals.len()];
        let done = out.par_iter_mut().zip(deals).all(|(result, deal)| {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            *result = price(deal);
            true
        });
        if !done {
            return false;
        }
        for result in out {
            let Some(result) = result else {
                underflow = true;
                return false;
            };
            include(result);
        }
        true
    })?;
    if underflow {
        return Err(
            "Line probability too small to estimate reliably. Choose an earlier decision.".into(),
        );
    }

    Ok(interval)
}

impl Report {
    /// Measure one decision on the original tree. Use `tree.replay(line)?.index()`
    /// to select the node. The same seed and offset replay the same proposals.
    /// Disjoint intervals are the caller's responsibility across repeated probes.
    ///
    /// Each accepted private tuple and common runout already includes range
    /// weights and removal of every seat's cards. Weight it once by the product
    /// of all prefix action probabilities, including folds and own actions.
    /// The work limit is two billion units including the entire continuation
    /// and all paired comparisons. A positive line weight too small to square
    /// in normal f64 is an error. Cancellation discards the chart.
    pub fn chart(
        &self,
        tree: &Tree,
        node: usize,
        o: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let start = o.start(self.proposals.end)?;
        if self.accepted == 0 || self.iterations == 0 || self.ranges.len() != tree.seats {
            return Err("A chart requires observed training deals and the original seats.".into());
        }
        let target = tree
            .node(node)
            .filter(|n| n.actor().is_some())
            .ok_or("Select a preflop decision on this tree.")?;
        let mut sampler = self.sampler_at(start)?;
        let plan = Plan::new(tree, sampler.ranges(), plan::Task::Chart(o, node))?;
        self.validate_profile(tree, sampler.ranges())?;
        let d = self.decision(node).expect("validated decision");
        let walk = Walk::new(&plan, target);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(plan::STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut stats = stats::Rows::new(d);
        let interval = measure(
            &mut sampler,
            o.proposals,
            &pool,
            cancel,
            |deal| {
                walk.price(
                    plan.local[d.actor][deal.combos()[d.actor] as usize],
                    |i| {
                        let d = &self.decisions[i];
                        let h = &d.hands[plan.local[d.actor][deal.combos()[d.actor] as usize]];
                        (h.strategy.as_slice(), h.policy_trained)
                    },
                    |node| {
                        node.settle(deal.ranks()).expect("matching seat counts").net[d.actor] as f64
                    },
                )
            },
            |result| stats.add(d, result),
        )?;
        let Some(interval) = interval else {
            return Ok(None);
        };
        let chart = stats.finish(self.seed, interval, d);
        Ok((!cancel.load(Ordering::Relaxed)).then_some(chart))
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::table) struct Outcome {
    pub hand: usize,
    pub weight: f64,
    pub prefix: bool,
    pub suffix: bool,
    pub ticks: [f64; ACTIONS],
}

pub(super) struct Walk<'a> {
    target: Node<'a>,
    branch: Vec<usize>,
    pub(super) prefix: Vec<(usize, usize)>,
}

impl<'a> Walk<'a> {
    pub(super) fn new(plan: &Plan, target: Node<'a>) -> Self {
        let mut node = target.index();
        let mut branch = vec![0; plan.tree.node_count()];
        let mut prefix = Vec::with_capacity(DEPTH);
        // Children are contiguous and follow their parent in the public tree.
        for (i, b) in plan.branches.iter().enumerate().rev() {
            branch[b.node] = i;
            if (b.first..b.first + b.len).contains(&node) {
                prefix.push((i, node - b.first));
                node = b.node;
            }
        }
        prefix.reverse();
        Self {
            target,
            branch,
            prefix,
        }
    }

    pub(super) fn price<'p>(
        &self,
        hand: usize,
        policy: impl Fn(usize) -> (&'p [f64], bool),
        payoff: impl Fn(Node<'a>) -> f64,
    ) -> Option<Outcome> {
        let mut out = Outcome {
            hand,
            weight: 1.,
            ..Default::default()
        };
        for &(i, a) in &self.prefix {
            let (mix, trained) = policy(i);
            out.prefix |= !trained;
            let p = mix[a];
            if p == 0. {
                out.weight = 0.;
                return Some(out);
            }
            out.weight *= p;
        }
        if !(out.weight * out.weight).is_normal() {
            return None;
        }
        for (slot, (_, child)) in self.target.choices().enumerate() {
            out.ticks[slot] = self.value(child, &policy, &payoff, &mut out.suffix);
        }
        Some(out)
    }

    // Depth is bounded by the table rules. Visit only the selected subtree.
    fn value<'p>(
        &self,
        node: Node<'a>,
        policy: &impl Fn(usize) -> (&'p [f64], bool),
        payoff: &impl Fn(Node<'a>) -> f64,
        fallback: &mut bool,
    ) -> f64 {
        if node.actor().is_none() {
            return payoff(node);
        }
        let (mix, trained) = policy(self.branch[node.index()]);
        *fallback |= !trained;
        node.choices()
            .zip(mix)
            .filter(|(_, p)| **p > 0.)
            .map(|((_, child), p)| p * self.value(child, policy, payoff, fallback))
            .sum()
    }
}

// Charge all possible continuations regardless of the frozen frequencies.
// At most 2^18 nodes, nine seats, 1326 hands per range and 20M proposals.
pub(super) fn budget(target: Node<'_>, options: Options, hands: u64, lookup: bool) -> (u64, u64) {
    fn cost(n: Node<'_>, leaf: u64) -> u64 {
        if n.actor().is_none() {
            return leaf;
        }
        2 + n.choices().map(|(_, c)| cost(c, leaf)).sum::<u64>()
    }
    let seats = target.bets().len() as u64;
    let actions = target.choices().len() as u64;
    // The six-seat opening prepares winners for every mask once per deal.
    // A leaf then looks up the payout slot and reads its net amount.
    // Other games settle every pot against the live players at each leaf.
    let (prepare, leaf) = if lookup {
        (1 << seats, 2)
    } else {
        (0, seats * seats)
    };
    let per_deal = 16 * seats
        + prepare
        + DEPTH as u64
        + cost(target, leaf)
        + 3 * (actions + actions * (actions + 1) / 2);
    let rows = hands + CLASSES as u64 + 1;
    let bytes =
        evaluate::BLOCK * size_of::<Option<Outcome>>() + DEPTH * size_of::<(usize, usize)>();
    let per_row = size_of::<Accumulator>()
        + size_of::<Combo>()
        + ACTIONS * size_of::<f64>()
        + ACTIONS * (ACTIONS + 1) / 2 * size_of::<Estimate>();
    (
        u64::from(options.proposals) * per_deal + rows * 64,
        bytes as u64 + rows * per_row as u64,
    )
}

#[test]
fn unseen_and_off_path_hands_do_not_get_a_price() -> Result<(), String> {
    use crate::table::{Game, Menu, sampled};
    let tree = Tree::new(
        &Game {
            stacks: vec![10; 2],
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
    )?;
    let stop = AtomicBool::new(false);
    let train = sampled::Options {
        batches: 1,
        batch_size: 1,
        ..Default::default()
    };
    let mut p = sampled::solve(&tree, &["AcAh", "KcKs,9s9d"], train, &stop)?.unwrap();
    let node = tree.replay(&[(0, Action::RaiseTo(10))])?.index();
    let chart = |p: &Report, proposals| {
        let options = Options {
            proposals,
            ..Default::default()
        };
        p.chart(&tree, node, options, &stop).unwrap().unwrap()
    };
    let measured = chart(&p, 128);
    assert_eq!(measured.total.trained, 1);
    let reply = measured.total.conditional.unwrap();
    assert!(reply.mix.is_none() && reply.actor_fallback > 0);
    assert_eq!(reply.values[0].ticks, -2.);
    let single = chart(&p, 1);
    assert!(
        single
            .combos
            .iter()
            .any(|h| h.row.dealt == 0 && h.row.conditional.is_none())
    );

    // The trainer starts with positive mass on every action. Model an exact zero here.
    p.decisions[0].hands[0].strategy = vec![1., 0.];
    p.identity = p.identity_for(&tree);
    let off = chart(&p, 128);
    assert!(off.total.dealt > 0 && off.total.reached == 0 && off.total.conditional.is_none());
    Ok(())
}
