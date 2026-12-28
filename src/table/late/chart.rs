//! Fresh-deal action prices at all preflop decisions in one pass.
//! Force each choice on the same deal and follow the frozen policy
//! afterwards, including all subsequent moves by the original actor.

use super::{
    Deal, Profile,
    evaluate::{BLOCK, Pass, STACK},
    plan::*,
};
pub use crate::table::sampled::chart::{Options, Row};
use crate::table::{
    Action,
    deals::sample::STREAM_END,
    heads_up::CLASSES,
    sampled::chart::{Accumulator, Outcome},
};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

const DECISIONS_PREFLOP: usize = 14;
type Sample = [Outcome; DECISIONS_PREFLOP];

#[derive(Debug, PartialEq)]
pub struct Chart {
    pub node: usize,
    /// Seat 3, 4 or 5 in the original six-seat game.
    pub actor: usize,
    pub actions: Vec<Action>,
    /// AA to 22, suited above the diagonal. Training counts describe
    /// the shared class. Combos give the number of physical holdings.
    pub classes: Vec<Row>,
    /// Divide total.weight by the proposal count for the line probability.
    pub total: Row,
}

#[derive(Debug, PartialEq)]
pub struct Prices {
    pub seed: u64,
    pub proposals: Range<u64>,
    pub charts: Vec<Chart>,
}

impl Prices {
    pub fn chart(&self, node: usize) -> Option<&Chart> {
        self.charts.iter().find(|c| c.node == node)
    }
}

struct Stats {
    classes: Vec<Accumulator>,
    total: Accumulator,
}

impl Profile {
    /// Net ticks from before the blinds, four ticks per big blind.
    /// Set skip to the combined fit and test lengths to reserve both
    /// intervals after training. Repeating an offset reuses the deals.
    /// Inspect effective sample size, fallback counts and paired errors
    /// before interpreting small differences.
    pub fn prices(&self, o: Options, cancel: &AtomicBool) -> Result<Option<Prices>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=20_000_000).contains(&o.proposals)
            || !(1..=16).contains(&o.threads)
            || !(1..=256).contains(&o.max_memory_mb)
        {
            return Err("Choose 1–20000000 deals, 1–16 workers and 1–256 MiB.".into());
        }
        let count = u64::from(o.proposals);
        let start = self
            .proposals()
            .end
            .checked_add(o.skip)
            .filter(|&s| s <= STREAM_END - count)
            .ok_or("Chart deals exceed the proposal stream.")?;
        let bytes = o.threads * STACK
            + BLOCK * size_of::<Sample>()
            + 1024 * 1024
            + DECISIONS_PREFLOP
                * (CLASSES + 1)
                * (size_of::<Accumulator>() + size_of::<Row>() + 256);
        if bytes > o.max_memory_mb * 1024 * 1024 {
            return Err(format!(
                "Pricing needs {} MiB beyond the profile.",
                bytes.div_ceil(1024 * 1024)
            ));
        }
        let early: Vec<_> = self.plan.branches.iter().filter(|b| !b.flop).collect();
        if early.len() != DECISIONS_PREFLOP {
            return Err("Unexpected preflop decision count.".into());
        }
        let mut stats: Vec<_> = early
            .iter()
            .map(|b| {
                let mut total = Accumulator::default();
                let classes = (0..CLASSES)
                    .map(|i| {
                        let multiplicity = match (i / 13).cmp(&(i % 13)) {
                            std::cmp::Ordering::Equal => 6,
                            std::cmp::Ordering::Less => 4,
                            std::cmp::Ordering::Greater => 12,
                        };
                        let mut row = Accumulator::default();
                        let coverage = self.rows[b.start + i].coverage;
                        row.include(coverage, multiplicity);
                        total.include(coverage, multiplicity);
                        row
                    })
                    .collect();
                Stats { total, classes }
            })
            .collect();
        let proposals = start..start + count;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let pass = Pass {
            profile: self,
            pool,
            cancel,
        };
        let mut invalid = false;
        let complete = pass.draw(
            proposals.clone(),
            [Outcome::default(); DECISIONS_PREFLOP],
            |out, deal| self.price_deal(deal, out),
            |out| {
                for ((b, s), c) in early.iter().zip(&mut stats).zip(out) {
                    if c.weight != 0. && !(c.weight * c.weight).is_normal() {
                        invalid = true;
                        continue;
                    }
                    let hand = &self.rows[b.start + c.hand];
                    let fallback = hand.coverage.counterfactual == 0;
                    s.classes[c.hand].record(hand.strategy(), fallback, c);
                    s.total.record(hand.strategy(), fallback, c);
                }
            },
        )?;
        if !complete {
            return Ok(None);
        }
        if invalid {
            return Err("Line weight too small for a stable chart.".into());
        }
        let charts = early
            .into_iter()
            .zip(stats)
            .map(|(b, s)| {
                let weight = s.total.weight();
                let finish = |a: Accumulator| a.finish(weight, b.len);
                Chart {
                    node: b.node,
                    actor: 3 + b.actor,
                    actions: self
                        .tree()
                        .node(b.node)
                        .unwrap()
                        .choices()
                        .map(|(a, _)| a)
                        .collect(),
                    classes: s.classes.into_iter().map(finish).collect(),
                    total: finish(s.total),
                }
            })
            .collect();
        Ok(Some(Prices {
            seed: self.options().seed,
            proposals,
            charts,
        }))
    }

    fn price_deal(&self, deal: Deal, out: &mut Sample) {
        let keys = keys(&deal);
        let mut reach = [0.; NODES];
        let mut prefix = [false; NODES];
        reach[0] = 1.;
        let early = || self.plan.branches.iter().filter(|b| !b.flop);
        for b in early() {
            let hand = &self.rows[b.row(&keys)];
            for (a, &p) in hand.strategy().iter().enumerate() {
                let j = b.first + a;
                let w = reach[b.node] * p;
                reach[j] = if p > 0. && reach[b.node] > 0. && w == 0. {
                    f64::NAN
                } else {
                    w
                };
                prefix[j] = prefix[b.node] || hand.coverage.counterfactual == 0;
            }
        }
        let mut values = [[0.; 3]; NODES];
        let mut fallback = [false; NODES];
        for &(leaf, v) in self.plan.leaves(&deal) {
            values[leaf] = v;
        }
        for b in self.plan.branches.iter().rev() {
            let hand = &self.rows[b.row(&keys)];
            let mut net = [0.; 3];
            let mut missing = hand.coverage.counterfactual == 0;
            for (a, &p) in hand.strategy().iter().enumerate() {
                let j = b.first + a;
                missing |= p > 0. && fallback[j];
                for (v, x) in net.iter_mut().zip(values[j]) {
                    *v += p * x;
                }
            }
            values[b.node] = net;
            fallback[b.node] = missing;
        }
        for (b, c) in early().zip(out) {
            c.hand = keys[b.actor] % CLASSES;
            c.weight = reach[b.node];
            c.prefix = prefix[b.node];
            // Even a currently unplayed action can enter an unsupported line.
            c.suffix = false;
            for a in 0..b.len {
                c.ticks[a] = values[b.first + a][b.actor];
                c.suffix |= fallback[b.first + a];
            }
        }
    }
}
