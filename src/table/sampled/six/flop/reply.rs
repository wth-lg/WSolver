//! Fit an empirical response per live seat against all other players.
//! Add the weighted net of each terminal to the last action by that seat.
//! Work backwards, crediting a later decision's best sum to its parent
//! action. No matrix over six private ranges and all leaves is needed.
mod score;
pub use score::{Seat, Test};

use super::super::{Reply, Sampling, Showdown};
use super::{COMBOS, Deal, SEATS, Study};
use crate::table::sampled::{chart::Options, evaluate::Interval, plan::STACK};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

const BLOCK: usize = 8192;
const LANES: usize = 8;
const KEEP: u8 = u8::MAX;

/// Fitted on this study's hidden deals, disjoint from training.
/// Keep the original mixed strategy for each unsupported hand.
pub struct Replies<'a> {
    study: &'a Study,
    fit: Interval,
    selected: Vec<u8>,
    counts: Vec<u32>,
    bytes: usize,
}

impl Replies<'_> {
    pub fn study(&self) -> &Study {
        self.study
    }
    pub fn fit(&self) -> &Interval {
        &self.fit
    }
    pub fn fit_bytes(&self) -> usize {
        self.bytes
    }

    pub fn choice(&self, node: usize, combo: u16) -> Option<Reply> {
        self.study.hand(node, combo)?;
        let i = self.study.by_node[node];
        let row = i * COMBOS + combo as usize;
        let d = &self.study.decisions()[i];
        Some(Reply {
            samples: self.counts[row],
            action: d.actions.get(self.selected[row] as usize).copied(),
        })
    }
}

struct Lane {
    sums: Vec<f64>,
    counts: Vec<u32>,
}

struct Pay<'a> {
    study: &'a Study,
    deal: &'a Deal,
    showdown: Showdown<'a>,
}

impl Pay<'_> {
    fn credit(&self, lane: &mut Lane, node: usize, others: [f64; SEATS], mut last: [usize; SEATS]) {
        let i = self.study.by_node[node];
        let Some(b) = self.study.branches.get(i) else {
            let net = self.showdown.net(node).unwrap();
            for s in 0..SEATS {
                if last[s] != usize::MAX {
                    lane.sums[last[s]] += others[s] * net[s] as f64;
                }
            }
            return;
        };
        let a = b.actor;
        let h = self.deal.hands[a] as usize;
        let mix = self.study.decisions()[i].hands[h].strategy();
        if others[a] > 0. {
            lane.counts[b.row + h] += 1;
        }
        for (j, &p) in mix.iter().enumerate() {
            // The responder can take an action they never played in training.
            // All other players' counterfactual reaches include this move.
            let mut next = others.map(|x| x * p);
            next[a] = others[a];
            last[a] = b.start + h * b.len + j;
            self.credit(lane, b.first + j, next, last);
        }
    }
}

impl Study {
    /// Skip proposals after the end of flop training. The six earlier hands
    /// remain hidden and the weights correct for the focused proposal.
    pub fn fit_replies(
        &self,
        o: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Replies<'_>>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let training = self.options();
        let start =
            o.start(training.start + u64::from(training.batches) * training.batch_size as u64)?;
        let end = start + u64::from(o.proposals);
        self.plan().fresh(training.seed, start, end - start)?;
        let nodes = self.by_node.len();
        let cells = (nodes - 1) * COMBOS;
        let rows = self.branches.len() * COMBOS;
        let bytes = (3 << 20)
            + o.threads * STACK
            + BLOCK * size_of::<Deal>()
            + LANES * (8 * cells + 4 * rows)
            + rows;
        if bytes > o.max_memory_mb << 20 {
            return Err("Allow more memory or use fewer sizes for the response check.".into());
        }
        if (end - start) * (192 + 2 * nodes) as u64 + ((cells + rows) * LANES) as u64
            > 2_000_000_000
        {
            return Err("Reduce the number of response fitting deals.".into());
        }
        let mut chance =
            self.plan()
                .start()
                .chance(training.seed, start, Sampling::Focused, None)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut lanes: Vec<_> = (0..LANES)
            .map(|_| Lane {
                sums: vec![0.; cells],
                counts: vec![0; rows],
            })
            .collect();
        let mut accepted = 0;
        while chance.position() < end {
            let count = BLOCK.min((end - chance.position()) as usize);
            let Some(deals) =
                chance.for_payouts(count, &pool, cancel, self.plan().start().live_mask())?
            else {
                return Ok(None);
            };
            accepted += deals.len() as u32;
            let done = pool.install(|| {
                lanes.par_iter_mut().enumerate().all(|(i, lane)| {
                    let cut = |i: usize| i * deals.len() / LANES;
                    for d in &deals[cut(i)..cut(i + 1)] {
                        if cancel.load(Ordering::Relaxed) {
                            return false;
                        }
                        Pay {
                            study: self,
                            deal: d,
                            showdown: self.plan().showdown(d.ranks),
                        }
                        .credit(
                            lane,
                            0,
                            [d.weight; SEATS],
                            [usize::MAX; SEATS],
                        );
                    }
                    true
                })
            });
            if !done {
                return Ok(None);
            }
        }
        if accepted == 0 {
            return Err("No response fitting deals. Increase the sample.".into());
        }
        let mut sums = lanes.into_iter();
        let mut fit = sums.next().unwrap();
        for lane in sums {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for (v, x) in fit.sums.iter_mut().zip(lane.sums) {
                *v += x;
            }
            for (v, x) in fit.counts.iter_mut().zip(lane.counts) {
                *v += x;
            }
        }
        let mut selected = vec![KEEP; rows];
        for b in self.branches.iter().rev() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for h in 0..COMBOS {
                if fit.counts[b.row + h] == 0 {
                    continue;
                }
                let at = b.start + h * b.len;
                let mut best = 0;
                for j in 1..b.len {
                    if fit.sums[at + j] > fit.sums[at + best] {
                        best = j;
                    }
                }
                selected[b.row + h] = best as u8;
                if let Some((offset, stride)) = b.previous {
                    fit.sums[offset + h * stride] += fit.sums[at + best];
                }
            }
        }
        let interval = Interval {
            proposals: start..end,
            accepted,
        };
        Ok((!cancel.load(Ordering::Relaxed)).then_some(Replies {
            study: self,
            fit: interval,
            selected,
            counts: fit.counts,
            bytes,
        }))
    }
}
