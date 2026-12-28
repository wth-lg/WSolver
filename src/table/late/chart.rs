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
type Sample = [Price; DECISIONS_PREFLOP];

/// Low and high net values, in ticks, for the same conditional sample.
/// Only subsequent rows with zero counterfactual training support can
/// change. At each such row allow any legal action, even separately by
/// hidden deal and player being valued. Real strategies cannot see all
/// of that information, so the range can be conservative. These endpoints
/// exclude sampling error, training error on observed rows and all
/// variation in the likelihood of reaching the priced decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Continuation {
    pub low: f64,
    pub high: f64,
}

// Distances from the central, frozen-policy estimate. Keep the exact
// estimate at both ends whenever the continuation is fully observed.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Spread {
    down: f64,
    up: f64,
}

impl Spread {
    fn add(&mut self, other: Self, w: f64) {
        self.down += w * other.down;
        self.up += w * other.up;
    }
    fn range(self, row: &Row, a: usize) -> Option<Continuation> {
        let ticks = row.conditional.as_ref()?.values.get(a)?.ticks;
        Some(Continuation {
            low: ticks - self.down / row.weight,
            high: ticks + self.up / row.weight,
        })
    }
}

type Changes = [Spread; 3];

#[derive(Clone, Copy, Default)]
struct Price {
    action: Outcome,
    changes: Changes,
}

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
    changes: Vec<Changes>,
    all: Changes,
}

impl Chart {
    /// Sensitivity of a class price to unseen continuation rows.
    pub fn continuation(&self, class: usize, action: usize) -> Option<Continuation> {
        self.changes
            .get(class)?
            .get(action)?
            .range(self.classes.get(class)?, action)
    }

    /// Sensitivity of a full-range price, with the same prefix weights.
    pub fn total_continuation(&self, action: usize) -> Option<Continuation> {
        self.all.get(action)?.range(&self.total, action)
    }
}

#[derive(Debug, PartialEq)]
pub struct Prices {
    pub seed: u64,
    /// Half-open range used to train the profile behind these charts.
    pub training: Range<u64>,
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
    changes: Vec<Changes>,
    all: Changes,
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
                * (size_of::<Accumulator>() + size_of::<Row>() + size_of::<Changes>() + 256);
        if bytes > o.max_memory_mb * 1024 * 1024 {
            return Err(format!(
                "Pricing needs {} MiB beyond the profile.",
                bytes.div_ceil(1024 * 1024)
            ));
        }
        let early: Vec<_> = self.plan.branches.iter().filter(|b| !b.flop).collect();
        if early.len() != DECISIONS_PREFLOP
            || early.iter().any(|b| {
                self.tree()
                    .node(b.node)
                    .unwrap()
                    .choices()
                    .next()
                    .map(|x| x.0)
                    != Some(Action::Fold)
            })
        {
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
                Stats {
                    total,
                    classes,
                    changes: vec![Changes::default(); CLASSES],
                    all: Changes::default(),
                }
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
            [Price::default(); DECISIONS_PREFLOP],
            |out, deal| self.price_deal(deal, out),
            |out| {
                for ((b, s), price) in early.iter().zip(&mut stats).zip(out) {
                    let c = &price.action;
                    if c.weight != 0. && !(c.weight * c.weight).is_normal() {
                        invalid = true;
                        continue;
                    }
                    let hand = &self.rows[b.start + c.hand];
                    let fallback = hand.coverage.counterfactual == 0;
                    s.classes[c.hand].record(hand.strategy(), fallback, c);
                    s.total.record(hand.strategy(), fallback, c);
                    if c.suffix && c.weight > 0. {
                        for a in 0..b.len {
                            s.changes[c.hand][a].add(price.changes[a], c.weight);
                            s.all[a].add(price.changes[a], c.weight);
                        }
                    }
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
                    changes: s.changes,
                    all: s.all,
                }
            })
            .collect();
        Ok(Some(Prices {
            seed: self.options().seed,
            training: self.proposals(),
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
        let mut changes = [Changes::default(); NODES];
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
            if missing {
                let mut spread = Changes::default();
                for (a, &p) in hand.strategy().iter().enumerate() {
                    let j = b.first + a;
                    for (h, s) in spread.iter_mut().enumerate() {
                        let z = changes[j][h];
                        if hand.coverage.counterfactual == 0 {
                            let shift = values[j][h] - net[h];
                            s.down = s.down.max(z.down - shift);
                            s.up = s.up.max(z.up + shift);
                        } else {
                            s.add(z, p);
                        }
                    }
                }
                changes[b.node] = spread;
            }
        }
        for (b, price) in early().zip(out) {
            let c = &mut price.action;
            c.hand = keys[b.actor] % CLASSES;
            c.weight = reach[b.node];
            c.prefix = prefix[b.node];
            // Even a currently unplayed action can enter an unsupported line.
            c.suffix = false;
            for a in 0..b.len {
                c.ticks[a] = values[b.first + a][b.actor];
                // A fold fixes this seat's loss even if the other two play on.
                // Ignore roundoff from averaging that same loss down the line.
                if a != 0 {
                    price.changes[a] = changes[b.first + a][b.actor];
                }
                c.suffix |= fallback[b.first + a];
            }
        }
    }
}
