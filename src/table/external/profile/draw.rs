//! Sample the product of player ranges conditional on all private
//! cards being distinct. Folded hands affect the law of every board.

use super::{CLASSES, Reach, Sample, Sampler};
use crate::table::heads_up::class_index;
use rayon::ThreadPool;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

pub struct Draws {
    sampler: Sampler,
    ratios: Vec<[f64; CLASSES]>,
    weights: Vec<f64>,
}

pub struct Deals<'a> {
    pub proposals: Range<u64>,
    pub collisions: usize,
    /// Disjoint hands in proposal order, including folds.
    pub deals: &'a [Sample],
    /// One factor per accepted deal. Use weighted sums for training
    /// and divide by the sum of weights when estimating a mean.
    pub weights: &'a [f64],
}

impl Reach {
    /// Set up one disjoint random stream for a training or evaluation
    /// interval. At the table root, use the original uniform shuffle.
    pub fn draws(&self, seed: u64, start: u64) -> Result<Draws, String> {
        let mut sampler = Sampler::uniform(self.weights.len(), seed, start)?;
        let mut ratios = Vec::new();
        if !self.steps().is_empty() {
            // Scale each row by its maximum. Round tickets up so the
            // proposal includes every possible target combination.
            const UNIT: f64 = (1 << 24) as f64;
            let mut tickets = Vec::with_capacity(self.weights.len());
            for row in &self.weights {
                let top = row.iter().copied().fold(0., f64::max);
                if !top.is_normal() {
                    return Err("An earlier move left no usable hands.".into());
                }
                let scaled = row.map(|w| w / top);
                let q = scaled.map(|w| ((w * UNIT).ceil().max(1.) / UNIT) as f32);
                ratios.push(std::array::from_fn(|h| scaled[h] / f64::from(q[h])));
                tickets.push(q);
            }
            sampler.reweight(|s, id| tickets[s][class_index(id as usize).unwrap()])?;
        }
        Ok(Draws {
            sampler,
            ratios,
            weights: Vec::new(),
        })
    }
}

impl Draws {
    /// A collision rejects the entire proposal. Do not redraw just
    /// the colliding hand, which would bias earlier players' ranges.
    pub fn next_batch(
        &mut self,
        count: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Deals<'_>>, String> {
        let Some(batch) = self.sampler.next_batch(count, pool, stop)? else {
            return Ok(None);
        };
        self.weights.clear();
        self.weights.resize(batch.deals.len(), 1.);
        if !self.ratios.is_empty() {
            for (w, d) in self.weights.iter_mut().zip(batch.deals) {
                // Per-seat normalization constants cancel in a weighted
                // mean and are common to all regret updates in a fit.
                for (r, &id) in self.ratios.iter().zip(d.combos()) {
                    *w *= r[class_index(id as usize).unwrap()];
                }
                if !w.is_normal() {
                    return Err(
                        "The combined range weights are too small. Shorten the line.".into(),
                    );
                }
            }
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        Ok(Some(Deals {
            proposals: batch.proposals,
            collisions: batch.collisions,
            deals: batch.deals,
            weights: &self.weights,
        }))
    }
}
