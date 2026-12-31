use super::{Chart, Estimate, Pricing, class_index};
use rayon::{ThreadPool, prelude::*};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

/// One proposed alternative per hand, chosen on the chart and tested
/// on fresh, naturally distributed deals. All later choices are fixed.
/// A negative gain is possible. This is not an exploitability bound.
#[derive(Clone, Debug, PartialEq)]
pub struct Challenge {
    pub chart: Chart,
    /// Action index in decision order, for each of the 169 classes.
    pub actions: Vec<usize>,
    pub test: Range<u64>,
    pub effective: f64,
    /// Net ticks with the original strategy, including uniform fallbacks.
    pub original: Estimate,
    pub changed: Estimate,
    pub gain: Estimate,
    /// Estimated fraction of test hands with no evidence at this decision.
    pub unseen: f64,
    /// Probability of a later fallback under the original and changed play.
    pub later: [f64; 2],
}

#[derive(Default)]
struct Trial {
    weight: f64,
    original: f64,
    changed: f64,
    unseen: bool,
    later: [f64; 2],
}

impl Pricing<'_> {
    /// Reserve 169 * per_class proposals, then a separate test set.
    /// The chart chooses a response without seeing any test outcomes.
    pub fn challenge(
        &self,
        start: u64,
        per_class: usize,
        test: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Challenge>, &'static str> {
        if !(2..=262144).contains(&test)
            || !(2..=65536).contains(&per_class)
            || start > (1 << 31) - (169 * per_class + test) as u64
        {
            return Err(
                "Use 2–65536 deals per hand and 2–262144 more for the check, ending by 2^31.",
            );
        }
        let Some(chart) = self.chart(start, per_class, pool, stop)? else {
            return Ok(None);
        };
        let n = self.decision.actions.len();
        let actions = chart
            .hands
            .iter()
            .map(|h| {
                let mut best = 0;
                for a in 1..n {
                    if h.values.action(a).unwrap().mean > h.values.action(best).unwrap().mean {
                        best = a;
                    }
                }
                best
            })
            .collect::<Vec<_>>();
        let begin = chart.proposals.end;
        let mut trials = (0..test).map(|_| Trial::default()).collect::<Vec<_>>();
        pool.install(|| {
            trials.par_iter_mut().enumerate().try_for_each(|(j, row)| {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let proposal = begin + j as u64;
                let deal = self.hands.draw(self.profile.options.seed, proposal)?;
                let id = deal.deal.combos()[self.decision.actor];
                let h = class_index(id as usize).unwrap();
                let r = self.play(deal, proposal)?;
                let policy = self.decision.classes[h].strategy();
                let alternative = r.payoffs()[actions[h]];
                row.weight = r.weight;
                row.unseen = policy.is_none();
                row.changed = alternative.net as f64;
                row.later[1] = f64::from(alternative.fallback);
                for (i, y) in r.payoffs().iter().enumerate() {
                    let p = policy.map_or(1. / n as f64, |x| x[i]);
                    row.original += p * y.net as f64;
                    if y.fallback {
                        row.later[0] += p;
                    }
                }
                Ok::<_, &'static str>(())
            })
        })?;
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let w = trials.iter().map(|r| r.weight).sum::<f64>();
        let w2 = trials.iter().map(|r| r.weight * r.weight).sum::<f64>();
        if !w2.is_normal() {
            return Err("Too little weight to measure this change.");
        }
        let mean =
            |value: fn(&Trial) -> f64| trials.iter().map(|r| r.weight * value(r)).sum::<f64>() / w;
        let estimate = |f: fn(&Trial) -> f64| {
            let m = mean(f);
            let ss = trials
                .iter()
                .map(|r| (r.weight * (f(r) - m)).powi(2))
                .sum::<f64>();
            Estimate {
                mean: m,
                error: (ss * (test as f64 / (test - 1) as f64)).sqrt() / w,
            }
        };
        Ok(Some(Challenge {
            chart,
            actions,
            test: begin..begin + test as u64,
            effective: (w * w / w2).min(test as f64),
            original: estimate(|r| r.original),
            changed: estimate(|r| r.changed),
            gain: estimate(|r| r.changed - r.original),
            unseen: mean(|r| f64::from(r.unseen)),
            later: [mean(|r| r.later[0]), mean(|r| r.later[1])],
        }))
    }
}
