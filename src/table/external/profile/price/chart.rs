//! Stratify by the acting seat's 169 classes. All preflop policies,
//! past and future, are invariant to a common suit permutation, so one
//! physical pair per class suffices to estimate its conditional returns.
use super::{CLASSES, Pricing, Values, class_index};
use chop_solver::equity::COMBOS;
use rayon::{ThreadPool, prelude::*};
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq)]
pub struct ClassPrice {
    pub representative: u16,
    pub combinations: u8,
    /// Estimated probability of this class at this decision.
    pub probability: f64,
    pub values: Values,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    /// One independent interval per class, in grid order.
    pub proposals: Range<u64>,
    pub hands: Vec<ClassPrice>,
    /// Share of the entire range assigned to each action by observed
    /// rows. These entries plus [Self::unobserved] sum to one.
    pub frequencies: Vec<f64>,
    pub unobserved: f64,
}

impl Pricing<'_> {
    /// Allocate the same number of held-out deals to every class and
    /// weight them back to the distribution of hands in this position.
    /// The first interval is for AA, followed by AKs, down to 22.
    pub fn chart(
        &self,
        start: u64,
        per_class: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Chart>, &'static str> {
        if !(2..=65536).contains(&per_class) {
            return Err("Use 2 to 65536 evaluation deals per class.");
        }
        let count = (per_class * CLASSES) as u64;
        if start < self.profile.next() || start > (1 << 31) - count {
            return Err("Reserve a fresh evaluation interval after training, ending by 2^31.");
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut combos = [(0u16, 0u8); CLASSES];
        for id in 0..COMBOS {
            let slot = &mut combos[class_index(id).unwrap()];
            slot.0 = id as u16;
            slot.1 += 1;
        }
        let prior = &self.reach.weights[self.decision.actor];
        let hands = pool.install(|| {
            combos
                .into_par_iter()
                .enumerate()
                .map(|(h, (id, n))| {
                    let begin = start + (h * per_class) as u64;
                    let values = self.estimate(id, begin, per_class, pool, stop)?;
                    Ok(values.map(|values| ClassPrice {
                        representative: id,
                        combinations: n,
                        probability: f64::from(n) * prior[h] * values.removal,
                        values,
                    }))
                })
                .collect::<Result<Option<Vec<_>>, &'static str>>()
        })?;
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(mut hands) = hands else {
            return Ok(None);
        };
        let total = hands.iter().map(|x| x.probability).sum::<f64>();
        if !total.is_normal() {
            return Err("No usable weight at this decision.");
        }
        let mut frequencies = vec![0.; self.decision.actions.len()];
        let mut unobserved = 0.;
        for (row, hand) in self.decision.classes.iter().zip(&mut hands) {
            hand.probability /= total;
            if let Some(mix) = row.strategy() {
                for (p, x) in frequencies.iter_mut().zip(mix) {
                    *p += hand.probability * x;
                }
            } else {
                unobserved += hand.probability;
            }
        }
        Ok(Some(Chart {
            proposals: start..start + count,
            hands,
            frequencies,
            unobserved,
        }))
    }
}
