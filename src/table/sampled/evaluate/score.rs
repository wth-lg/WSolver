use super::{BLOCK, Estimate, Frozen, Plan, Sample, Seat};
use crate::table::MAX_SEATS;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default, Clone, Copy)]
struct Moment {
    mean: f64,
    m2: f64,
}

impl Moment {
    fn add(&mut self, x: f64, n: f64) {
        let diff = x - self.mean;
        self.mean += diff / n;
        self.m2 += diff * (x - self.mean);
    }

    fn estimate(self, n: f64) -> Estimate {
        Estimate {
            ticks: self.mean,
            standard_error: (n > 1.).then(|| (self.m2 / (n * (n - 1.))).sqrt()),
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(in crate::table::sampled) struct Pair {
    pub baseline: f64,
    pub deviation: f64,
}
type Values = [Pair; MAX_SEATS];

pub(in crate::table::sampled) struct Scoring {
    lanes: Vec<Vec<Values>>,
    outcomes: Vec<Values>,
    moments: Vec<[Moment; 3]>,
    count: u32,
}

impl Scoring {
    pub fn new(plan: &Plan) -> Self {
        Self {
            lanes: vec![vec![Values::default(); plan.tree.node_count()]; plan.lanes],
            outcomes: vec![Values::default(); BLOCK],
            moments: vec![[Moment::default(); 3]; plan.local.len()],
            count: 0,
        }
    }

    // Keep one paired observation per legal deal. A caller comparing
    // two profiles can combine their results before reducing in deal order.
    pub fn compute(
        &mut self,
        plan: &Plan,
        profile: &impl Frozen,
        response: impl Fn(usize, usize) -> Option<usize> + Sync,
        deals: &[Sample],
        cancel: &AtomicBool,
    ) -> Option<&[Values]> {
        let chunk = deals.len().div_ceil(plan.lanes);
        let outcomes = &mut self.outcomes[..deals.len()];
        let root = plan.branches.first().map_or(0, |b| b.node);
        let done = self
            .lanes
            .par_iter_mut()
            .zip(deals.par_chunks(chunk))
            .zip(outcomes.par_chunks_mut(chunk))
            .all(|((values, part), out)| {
                for (deal, result) in part.iter().zip(out) {
                    if cancel.load(Ordering::Relaxed) {
                        return false;
                    }
                    for (leaf, net) in profile.settlements(plan, deal) {
                        values[leaf] = net.map(|v| Pair {
                            baseline: v as f64,
                            deviation: v as f64,
                        });
                    }
                    for (i, b) in plan.branches.iter().enumerate().rev() {
                        let h = plan.local[b.actor][deal.combos()[b.actor] as usize];
                        let choice = response(i, b.row + h);
                        let mut total = Values::default();
                        for (a, &p) in profile.strategy(i, h).iter().enumerate() {
                            let child = &values[b.first + a];
                            for (v, q) in total[..plan.local.len()].iter_mut().zip(child) {
                                v.baseline += p * q.baseline;
                                v.deviation += p * q.deviation;
                            }
                        }
                        // Only the acting seat changes its own continuation.
                        if let Some(a) = choice {
                            total[b.actor].deviation = values[b.first + a][b.actor].deviation;
                        }
                        values[b.node] = total;
                    }
                    *result = values[root];
                }
                true
            });
        done.then_some(outcomes)
    }

    pub fn add(
        &mut self,
        plan: &Plan,
        profile: &impl Frozen,
        response: impl Fn(usize, usize) -> Option<usize> + Sync,
        deals: &[Sample],
        cancel: &AtomicBool,
    ) -> bool {
        if self
            .compute(plan, profile, response, deals, cancel)
            .is_none()
        {
            return false;
        }
        let outcomes = &self.outcomes[..deals.len()];
        // Welford updates in proposal order, pairing both policies on the same
        // board before computing the variance of their difference.
        for outcome in outcomes {
            self.count += 1;
            let n = f64::from(self.count);
            for ([base, deviation, change], v) in self.moments.iter_mut().zip(outcome) {
                base.add(v.baseline, n);
                deviation.add(v.deviation, n);
                change.add(v.deviation - v.baseline, n);
            }
        }
        true
    }

    pub fn finish(self, accepted: u32) -> Vec<Seat> {
        debug_assert_eq!(self.count, accepted);
        let n = f64::from(accepted);
        self.moments
            .into_iter()
            .map(|[base, deviation, change]| Seat {
                baseline: base.estimate(n),
                deviation: deviation.estimate(n),
                change: change.estimate(n),
            })
            .collect()
    }
}
