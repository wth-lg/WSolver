//! Evaluate the original policy and each unilateral change on common cards.
use super::{BLOCK, Deal, KEEP, Replies, SEATS, Sampling, Showdown};
use crate::table::sampled::{
    chart::{Accumulator, Estimate, Options},
    evaluate::Interval,
    plan::STACK,
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, PartialEq)]
pub struct Test {
    pub seed: u64,
    pub fit: Interval,
    pub test: Interval,
    pub effective_samples: f64,
    /// Test deals using an earlier fallback or reaching a missing policy
    /// with positive probability under the original strategy.
    pub fallback: u32,
    pub seats: [Seat; SEATS],
}

/// Big blind conversion is game-specific. All prices use net ticks from
/// before the blinds. Every alternative plays against the original opponents.
#[derive(Debug, PartialEq)]
pub struct Seat {
    pub original: Estimate,
    pub alternative: Estimate,
    /// Alternative minus original on the same cards. Can be negative.
    pub gain: Estimate,
    /// Test deals where the responder could reach a missing fit row and
    /// therefore kept the original strategy at that decision.
    pub kept: u32,
}

#[derive(Default)]
struct Values {
    base: [f64; SEATS],
    change: [f64; SEATS],
    kept: u8,
    fallback: bool,
}

impl Replies<'_> {
    fn values(&self, d: &Deal, show: &Showdown<'_>, node: usize) -> Values {
        let i = self.study.by_node[node];
        let Some(b) = self.study.branches.get(i) else {
            let net = show.net(node).unwrap().map(|v| v as f64);
            return Values {
                base: net,
                change: net,
                ..Values::default()
            };
        };
        let a = b.actor;
        let h = d.hands[a] as usize;
        let row = &self.study.decisions()[i].hands[h];
        let choice = self.selected[b.row + h];
        let mut out = Values {
            kept: if choice == KEEP { 1 << a } else { 0 },
            fallback: row.coverage.counterfactual == 0,
            ..Values::default()
        };
        for (j, &p) in row.strategy().iter().enumerate() {
            let q = if choice == KEEP {
                p
            } else {
                f64::from(j == choice as usize)
            };
            if p == 0. && q == 0. {
                continue;
            }
            let child = self.values(d, show, b.first + j);
            if p > 0. {
                out.fallback |= child.fallback;
            }
            for s in 0..SEATS {
                out.base[s] += p * child.base[s];
                let scale = if s == a { q } else { p };
                out.change[s] += scale * child.change[s];
                if scale > 0. {
                    out.kept |= child.kept & (1 << s);
                }
            }
        }
        out
    }

    /// Reserve a new test interval *after* fitting plus the requested skip.
    /// Error estimates cover the test sample conditional on both policies.
    /// A low gain against these alternatives is no equilibrium certificate.
    pub fn score(&self, o: Options, cancel: &AtomicBool) -> Result<Option<Test>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let start = o.start(self.fit.proposals.end)?;
        let end = start + u64::from(o.proposals);
        let seed = self.study.options().seed;
        let plan = self.study.plan();
        plan.fresh(seed, start, end - start)?;
        let bytes =
            (3 << 20) + o.threads * STACK + BLOCK * (size_of::<Deal>() + size_of::<Values>());
        if bytes > o.max_memory_mb << 20 {
            return Err("Allow more memory to test the new choices.".into());
        }
        let visits = 192 + 2 * plan.tree().node_count() as u64;
        if (end - start) * visits > 2_000_000_000 {
            return Err("Use fewer test deals.".into());
        }
        let mut chance = plan.start().chance(seed, start, Sampling::Focused, None)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut accepted = 0;
        let mut fallback = 0;
        let mut kept = [0; SEATS];
        let mut values = Vec::with_capacity(BLOCK);
        let mut rows: [Accumulator; SEATS] = std::array::from_fn(|_| Accumulator::default());
        while chance.position() < end {
            let count = BLOCK.min((end - chance.position()) as usize);
            let Some(deals) = chance.for_payouts(count, &pool, cancel, plan.start().live_mask())?
            else {
                return Ok(None);
            };
            accepted += deals.len() as u32;
            pool.install(|| {
                deals
                    .par_iter()
                    .map(|d| self.values(d, &plan.showdown(d.ranks), 0))
                    .collect_into_vec(&mut values)
            });
            for (d, v) in deals.iter().zip(&values) {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                fallback += u32::from(v.fallback || d.fallback != 0);
                for (s, row) in rows.iter_mut().enumerate() {
                    kept[s] += u32::from(v.kept & (1 << s) != 0);
                    row.observe(d.weight, &[v.base[s], v.change[s]]);
                }
            }
        }
        if accepted == 0 {
            return Err("No successful test deals. Increase the sample.".into());
        }
        let mass = rows[0].weight();
        let results = rows.map(|row| row.finish(mass, 2).conditional.unwrap());
        let effective_samples = results[0].effective_samples;
        let seats = std::array::from_fn(|s| {
            let result = &results[s];
            let kept = kept[s];
            Seat {
                original: result.values[0],
                alternative: result.values[1],
                gain: result.difference(1, 0).unwrap(),
                kept,
            }
        });
        let test = Interval {
            proposals: start..end,
            accepted,
        };
        Ok((!cancel.load(Ordering::Relaxed)).then_some(Test {
            seed,
            test,
            fit: Interval {
                proposals: self.fit.proposals.clone(),
                accepted: self.fit.accepted,
            },
            effective_samples,
            fallback,
            seats,
        }))
    }
}
