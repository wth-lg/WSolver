//! Fit one response per acting player and measure the chosen
//! deviations on new, independent draws. This sampled diagnostic
//! need not be positive. Even the first estimate is not an upper
//! bound on exploitability in a larger game.

use super::{COMBOS, Item};
use crate::table::{
    MAX_SEATS,
    external::board::{Figure, Fit, plan::STACK, policy::zeros, report::Moments},
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deviation {
    pub seat: usize,
    /// Best observed change on the proposals used for selection.
    pub selected: f64,
    /// Estimated change on the independent evaluation block, in ticks.
    pub measured: Figure,
    pub effective: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Checkup {
    /// First proposal of the response search.
    pub start: u64,
    /// First unused proposal after both equally sized blocks.
    pub end: u64,
    /// Proposals per actor in each block. A pair shares a proposal.
    pub draws: u32,
    pub changes: Vec<Deviation>,
}

impl Fit {
    /// Test a change of strategy at every decision in this round.
    /// Choose a disjoint offset after any preceding analyses.
    pub fn checkup(
        &self,
        offset: u64,
        draws: u32,
        stop: &AtomicBool,
    ) -> Result<Option<Checkup>, String> {
        let p = self.policy();
        let b = p.board();
        let plan = self.plan();
        let count = plan.actors().len().div_ceil(2) * draws as usize;
        let start = plan.end().saturating_add(offset);
        let end = start.saturating_add(2 * count as u64);
        if !(2..=1000000).contains(&draws) || end > b.proposals().end {
            return Err("Use 2–1000000 independent draws per block within this street.".into());
        }
        let cancelled = || stop.load(Ordering::Relaxed);
        if cancelled() {
            return Ok(None);
        }
        let workers = plan.workers.min(count);
        let deck = b.deck()?;
        let len = b.scratch_len();
        let mut lanes = (0..workers)
            .map(|_| Item::new(p.data.len(), len))
            .collect::<Result<Vec<_>, _>>()?;
        let mut delta = zeros(p.data.len())?;
        let mut choices = vec![0; b.tree().node_count() * COMBOS];
        let mut weights = [0.; MAX_SEATS];
        let mut selected = [0.; MAX_SEATS];
        let mut test: [Moments; MAX_SEATS] = std::array::from_fn(|_| Moments::default());
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        for choose in [true, false] {
            let base = if choose { start } else { start + count as u64 };
            for first in (0..count).step_by(workers) {
                if cancelled() {
                    return Ok(None);
                }
                let wave = &mut lanes[..workers.min(count - first)];
                let task = |i| plan.task(0, (first + i) % plan.per_batch()).unwrap();
                pool.install(|| {
                    wave.par_iter_mut().enumerate().try_for_each(|(i, lane)| {
                        let t = task(i);
                        if let Some(draw) =
                            deck.draw(t.pair, b.line().stream().0, base + (first + i) as u64)?
                        {
                            lane.evaluate(p, &draw, t.both);
                            if !choose && lane.mass != 0. {
                                let [a, b] = t.pair;
                                let mask = (1 << a) | if t.both { 1 << b } else { 0 };
                                lane.gain = p.measure(&mut lane.delta, &choices, mask);
                            }
                        } else {
                            lane.mass = 0.;
                        }
                        Ok::<(), &'static str>(())
                    })
                })?;
                for (i, lane) in wave.iter().enumerate() {
                    if lane.mass == 0. {
                        continue;
                    }
                    let t = task(i);
                    let seats = &t.pair[..if t.both { 2 } else { 1 }];
                    if choose {
                        for &s in seats {
                            weights[s] += lane.mass;
                        }
                        for (d, &v) in delta.iter_mut().zip(&lane.delta) {
                            *d += v;
                        }
                    } else {
                        for &s in seats {
                            test[s].add(&[lane.mass, lane.gain[s]]);
                        }
                    }
                }
            }
            if choose {
                selected = p.responses(&mut delta, &mut choices);
            }
        }
        if cancelled() {
            return Ok(None);
        }
        let mut changes = Vec::new();
        for &seat in plan.actors() {
            if weights[seat] <= 0. {
                return Err("No compatible hands to select a response.".into());
            }
            changes.push(Deviation {
                seat,
                selected: selected[seat] / weights[seat],
                measured: test[seat]
                    .estimate(draws, 1, None)
                    .ok_or("No compatible hands to measure the response.")?,
                effective: test[seat].effective(),
            });
        }
        Ok(Some(Checkup {
            start,
            end,
            draws,
            changes,
        }))
    }
}
