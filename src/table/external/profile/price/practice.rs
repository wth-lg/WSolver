//! Recheck one practice response on disjoint deal intervals. Agreement
//! measures stability against deal noise under one frozen set of policies.
use super::{Estimate, Pricing, Values, class_index};
use rayon::ThreadPool;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// All alternatives trailed by over two paired standard errors twice.
    Ahead,
    /// At least one alternative led by that margin twice.
    Behind,
    /// A tie, small difference or change in ordering.
    Close,
    /// Too little support for a directional label.
    Limited,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Review {
    pub signal: Signal,
    pub other: usize,
    /// Selected action less the comparison action, in half-blind ticks.
    pub gaps: [Estimate; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct TestedHand {
    samples: [Values; 2],
    actions: usize,
    caution: Option<&'static str>,
}

impl Pricing<'_> {
    /// Reserve 65,536 proposals that have not informed a hand selection.
    pub fn practice_check(
        &self,
        combo: u16,
        start: u64,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<TestedHand>, &'static str> {
        const N: usize = 32768;
        if start < self.profile.next() || start > (1 << 31) - 2 * N as u64 {
            return Err("Reserve two fresh checks ending by proposal 2^31.");
        }
        let h = class_index(combo.into()).ok_or("Choose a valid hand.")?;
        let row = &self.decision.classes[h];
        let actions = self.decision.actions.len();
        if row.updates < 8 || row.strategy().is_none() || actions < 2 {
            return Err("Choose a measured decision with at least eight updates and two moves.");
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(first) = self.estimate(combo, start, N, pool, stop)? else {
            return Ok(None);
        };
        let Some(second) = self.estimate(combo, start + N as u64, N, pool, stop)? else {
            return Ok(None);
        };
        let samples = [first, second];
        let caution = if self.reach.steps().is_empty() && self.profile.options().batches <= 64 {
            Some("The opening strategy is still a preview. Try more batches.")
        } else if self
            .reach
            .steps()
            .iter()
            .any(|s| s.fallback > 0.005 || s.thin > 0.25)
        {
            Some("An earlier move relied on hands with little training.")
        } else if samples.iter().any(|s| s.effective < 1024.) {
            Some("One check had fewer than 1,024 effective deals.")
        } else if samples
            .iter()
            .any(|s| (0..actions).any(|i| s.fallback(i).unwrap() >= 0.01))
        {
            Some("At least one move used untrained replies on 1% or more of the deal weight.")
        } else {
            None
        };
        Ok(Some(TestedHand {
            samples,
            actions,
            caution,
        }))
    }
}

impl TestedHand {
    pub fn samples(&self) -> &[Values; 2] {
        &self.samples
    }
    pub fn caution(&self) -> Option<&'static str> {
        self.caution
    }

    /// Prefer a consistent deficit to a close pairing, then a close pairing
    /// to a consistent lead. The threshold is a teaching rule, not a test
    /// of convergence or a confidence interval after selecting an action.
    pub fn review(&self, chosen: usize) -> Option<Review> {
        if chosen >= self.actions {
            return None;
        }
        let mut best = (3, f64::INFINITY);
        let mut result = None;
        for other in (0..self.actions).filter(|&i| i != chosen) {
            let gaps = self
                .samples
                .each_ref()
                .map(|v| v.difference(chosen, other).unwrap());
            let (rank, signal) = if gaps.iter().all(|x| x.mean < -2. * x.error) {
                (0, Signal::Behind)
            } else if gaps.iter().all(|x| x.mean > 2. * x.error) {
                (2, Signal::Ahead)
            } else {
                (1, Signal::Close)
            };
            let key = (rank, gaps[0].mean + gaps[1].mean);
            if key < best {
                best = key;
                result = Some(Review {
                    signal: if self.caution.is_some() {
                        Signal::Limited
                    } else {
                        signal
                    },
                    other,
                    gaps,
                });
            }
        }
        result
    }
}
