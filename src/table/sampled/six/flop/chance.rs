//! Sampling the earlier line given the board and optionally one private hand.
//! Future cards and opposing hands are for simulation and scoring only.
use super::super::Sampling;
use super::{COMBOS, Decision, Flop, Prior, SEATS};
use crate::{
    equity::multiway::sample::{Abort, Sampler},
    table::deals::sample::{MAX_BATCH, Sample},
};
use rayon::{ThreadPool, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

/// One accepted simulation. Never use a rank or an opposing hand as input
/// to a player's decision. Only the starting board is public.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Deal {
    pub board: [u8; 5],
    pub hands: [u16; SEATS],
    pub ranks: [u8; SEATS],
    /// Relative weight. Normalize over deals with the same proposal law.
    pub weight: f64,
    /// Seat bits where an earlier decision lacked support.
    pub fallback: u8,
}

#[derive(Clone, Copy, Default)]
struct Correction {
    scale: f64,
    fallback: bool,
}

/// Batches are deterministic in seed and absolute proposal number.
pub struct Chance {
    draw: Sampler,
    seed: u64,
    next: u64,
    corrections: Vec<Correction>,
    deals: Vec<Deal>,
}

impl Flop {
    // With focused proposals each ticket rounds upward, so this product
    // is also an acceptance probability. A fixed hand is certain in the
    // conditional distribution. Remove its constant correction.
    pub(super) fn for_play(
        &self,
        seed: u64,
        start: u64,
        hand: Option<u16>,
    ) -> Result<Chance, String> {
        let hero = self.first();
        let mut c = self.chance(seed, start, Sampling::Focused, hand.map(|id| (hero, id)))?;
        if let Some(id) = hand {
            c.corrections[hero * COMBOS + id as usize].scale = 1.;
        }
        Ok(c)
    }

    /// Focused sampling uses prior actions from all six seats. Balanced
    /// mixes each live seat with 25% uniform play for rare-hand coverage.
    /// Uniform is a reference proposal. Every mode corrects for its actual
    /// tickets and samples the same target conditional on the given cards.
    pub fn chance(
        &self,
        seed: u64,
        start: u64,
        sampling: Sampling,
        known: Option<(usize, u16)>,
    ) -> Result<Chance, String> {
        self.using_priors(seed, start, sampling, known, |s, id| self.prior(s, id))
    }

    /// Reweight before drawing rather than traversing a rare prefix for
    /// every new deal. For a fixed public line each seat's reach is a
    /// function only of its own cards. The shared deck still couples seats.
    pub(super) fn given_line(
        &self,
        seed: u64,
        start: u64,
        known: Option<(usize, u16)>,
        path: &[(&Decision, usize)],
    ) -> Result<Chance, String> {
        let mut reached = Vec::with_capacity(SEATS * COMBOS);
        for s in 0..SEATS {
            reached.extend((0..COMBOS).map(|i| self.prior(s, i as u16)));
        }
        for &(d, action) in path {
            let row = &mut reached[d.actor * COMBOS..(d.actor + 1) * COMBOS];
            for (prior, h) in row.iter_mut().zip(&d.hands) {
                let Some(prior) = prior else { continue };
                let p = h.strategy()[action];
                let product = prior.likelihood * p;
                if !product.is_finite() || (prior.likelihood > 0. && p > 0. && !product.is_normal())
                {
                    return Err("This line is too rare to price reliably.".into());
                }
                prior.likelihood = product;
                prior.fallback |= h.coverage.counterfactual == 0;
            }
        }
        // Conditional prices are unchanged by a constant per seat.
        // Scale the largest compatible ticket to one, including when
        // every hand takes this path with very small probability.
        for (s, row) in reached.as_chunks_mut::<COMBOS>().0.iter_mut().enumerate() {
            if let Some((seat, id)) = known
                && seat == s
            {
                let Some(Some(p)) = row.get_mut(id as usize) else {
                    return Err("This hand cannot reach this line.".into());
                };
                if p.likelihood <= 0. {
                    return Err("This hand cannot reach this line.".into());
                }
                p.likelihood = 1.;
                continue;
            }
            let largest = row
                .iter()
                .flatten()
                .map(|p| p.likelihood)
                .fold(0., f64::max);
            if largest == 0. {
                return Err("One seat cannot reach this line. Try a different move.".into());
            }
            for p in row.iter_mut().flatten() {
                p.likelihood /= largest;
            }
        }
        let chance = self.using_priors(seed, start, Sampling::Focused, known, |s, id| {
            reached[s * COMBOS + id as usize]
        })?;
        // The error estimate needs the squared joint correction. Bound it
        // before drawing so underflow cannot look like a card collision.
        let mut lower = 1.;
        for row in chance.corrections.as_chunks::<COMBOS>().0 {
            let smallest = row
                .iter()
                .map(|c| c.scale)
                .filter(|&q| q > 0.)
                .fold(1., f64::min);
            lower *= smallest;
        }
        if !(lower * lower).is_normal() {
            return Err("This line is too rare to price reliably.".into());
        }
        Ok(chance)
    }

    fn using_priors(
        &self,
        seed: u64,
        start: u64,
        sampling: Sampling,
        known: Option<(usize, u16)>,
        prior: impl Fn(usize, u16) -> Option<Prior>,
    ) -> Result<Chance, String> {
        if start >= Sampler::END {
            return Err("No deals remain in this stream.".into());
        }
        if let Some((seat, id)) = known
            && !prior(seat, id).is_some_and(|p| p.likelihood > 0.)
        {
            return Err("This hand cannot reach the selected board.".into());
        }
        let mut corrections = vec![Correction::default(); SEATS * COMBOS];
        let mut mean = [0.; SEATS];
        if sampling == Sampling::Balanced {
            let left = 52 - self.community().len();
            let pairs = left * (left - 1) / 2;
            for (s, v) in mean.iter_mut().enumerate() {
                if self.live_mask() & (1 << s) != 0 {
                    *v = (0..COMBOS)
                        .filter_map(|i| prior(s, i as u16))
                        .map(|p| p.likelihood)
                        .sum::<f64>()
                        / pairs as f64;
                }
            }
        }
        let draw = Sampler::on_board(self.community(), SEATS, |s, id| {
            if known.is_some_and(|(seat, combo)| s == seat && combo != id) {
                return 0.;
            }
            let prior = prior(s, id).unwrap();
            let target = prior.likelihood;
            if target == 0. {
                return 0.;
            }
            let q = match sampling {
                Sampling::Uniform => 1.,
                Sampling::Balanced if mean[s] > 0. => 0.75 * target + 0.25 * mean[s],
                _ => target,
            };
            // Dyadic weights are exact in f32 and in the ticket table.
            const UNIT: f64 = (1 << 24) as f64;
            let ticket = (q * UNIT).ceil().clamp(1., UNIT) / UNIT;
            corrections[s * COMBOS + id as usize] = Correction {
                scale: target / ticket,
                fallback: prior.fallback,
            };
            ticket as f32
        })?;
        Ok(Chance {
            draw,
            corrections,
            seed,
            next: start,
            deals: Vec::new(),
        })
    }
}

impl Chance {
    pub fn position(&self) -> u64 {
        self.next
    }

    /// Count attempts, including card collisions. An empty accepted slice
    /// gives no estimate. A cancellation consumes no proposal numbers.
    pub fn next_batch(
        &mut self,
        count: usize,
        pool: &ThreadPool,
        cancel: &AtomicBool,
    ) -> Result<Option<&[Deal]>, String> {
        self.for_payouts(count, pool, cancel, (1 << SEATS) - 1)
    }

    // The entire study shares one initial live set. All hands remain
    // in the deal and in the corrections, even when no pot uses their rank.
    pub(super) fn for_payouts(
        &mut self,
        count: usize,
        pool: &ThreadPool,
        cancel: &AtomicBool,
        live: u16,
    ) -> Result<Option<&[Deal]>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=MAX_BATCH).contains(&count) || self.next + count as u64 > Sampler::END {
            return Err("Check batch size and proposal interval.".into());
        }
        let draw = &self.draw;
        let corrections = &self.corrections;
        let seed = self.seed;
        let start = self.next;
        self.deals.resize(count, Deal::default());
        let result = pool.install(|| {
            self.deals
                .par_iter_mut()
                .enumerate()
                .try_for_each(|(i, slot)| {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(Abort::Cancelled);
                    }
                    *slot = draw
                        .draw(seed, start + i as u64, |board, hands| {
                            let sample = Sample::score_live(board, hands, live);
                            let mut weight = 1.;
                            let mut fallback = 0;
                            for (s, &id) in sample.combos().iter().enumerate() {
                                let c = corrections[s * COMBOS + id as usize];
                                weight *= c.scale;
                                fallback |= u8::from(c.fallback) << s;
                            }
                            Deal {
                                board,
                                hands: sample.combos().try_into().unwrap(),
                                ranks: sample.ranks().try_into().unwrap(),
                                weight,
                                fallback,
                            }
                        })?
                        .unwrap_or_default();
                    Ok(())
                })
        });
        if let Err(reason) = result {
            return reason.result();
        }
        self.deals.retain(|d| d.weight > 0.);
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.next += count as u64;
        Ok(Some(&self.deals))
    }
}
