//! Each distinct opponent action supplies one vector of reach weights.
//! Sum it by showdown outcome for every holding without storing deal pairs.

use super::{Hand, Values};
use crate::equity::{
    Outcome,
    omaha::sweep::{Ranked, Scratch},
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
struct Lane {
    scratch: Scratch,
    counts: Vec<Outcome>,
}

pub(super) struct Wide {
    ordered: [Vec<Ranked>; 2],
    chance: [Vec<Outcome>; 2],
    lanes: Vec<Lane>,
    pub matchups: usize,
}

impl Wide {
    pub(super) fn new(
        hands: &mut [Vec<Hand>; 2],
        mut ordered: [Vec<Ranked>; 2],
        stop: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        // A scale per seat cancels in chance conditioning. Leave the original
        // inputs alone for reporting. Keep products in the normal f64 range.
        let mut minimum = 1.;
        for side in &mut ordered {
            let largest = side.iter().map(|r| r.hand.weight).fold(0., f64::max);
            let mut smallest = 1f64;
            for r in side {
                r.hand.weight /= largest;
                smallest = smallest.min(r.hand.weight);
            }
            minimum *= smallest;
        }
        if !minimum.is_normal() {
            return Err("combined hand weight too small".into());
        }

        let width = hands[0][0].open.len + hands[1][0].open.len - 1;
        let mut lanes = Vec::with_capacity(width);
        lanes.resize_with(width, Lane::default);
        let lane = &mut lanes[0];
        lane.counts.resize(ordered[0].len(), Outcome::default());
        if lane
            .scratch
            .count(&ordered[0], &ordered[1], |_| 1., &mut lane.counts, stop)
            .is_none()
        {
            return Ok(None);
        }
        let matchups: usize = lane.counts.iter().map(|c| c.total() as usize).sum();
        if matchups == 0 {
            return Err("no legal pair of hands on this board".into());
        }

        let mut chance = [Vec::new(), Vec::new()];
        for seat in 0..2 {
            let other = &ordered[1 - seat];
            lane.counts.resize(ordered[seat].len(), Outcome::default());
            if lane
                .scratch
                .count(
                    &ordered[seat],
                    other,
                    |i| other[i].hand.weight,
                    &mut lane.counts,
                    stop,
                )
                .is_none()
            {
                return Ok(None);
            }
            chance[seat] = std::mem::take(&mut lane.counts);
            for (i, h) in hands[seat].iter_mut().enumerate() {
                h.prior = ordered[seat][i].hand.weight * chance[seat][i].total();
            }
        }
        let total: f64 = hands[0].iter().map(|h| h.prior).sum();
        for h in hands.iter_mut().flatten() {
            h.prior /= total;
        }
        Ok(Some(Self {
            ordered,
            chance,
            lanes,
            matchups,
        }))
    }

    pub(super) fn evaluate(
        &mut self,
        seat: usize,
        hands: &[Vec<Hand>; 2],
        bets: &[f64],
        average: bool,
        out: &mut [Values],
        stop: &AtomicBool,
    ) -> Option<()> {
        let hero = &self.ordered[seat];
        let other = &self.ordered[1 - seat];
        let opponent = &hands[1 - seat];
        let oop = seat == 0;
        let defend = opponent[0].open.len - 1;
        let open = hands[seat][0].open.len - 1;
        self.lanes
            .par_iter_mut()
            .enumerate()
            .try_for_each(|(k, lane)| {
                // Check, each opening bet, then each call. When IP bets,
                // OOP's call must also include the chance that OOP checked.
                let reach = |j: usize| {
                    let h = &opponent[j];
                    let w = other[j].hand.weight;
                    if k <= defend {
                        w * h.open.policy(average)[k]
                    } else {
                        let prior = if oop {
                            w
                        } else {
                            w * h.open.policy(average)[0]
                        };
                        prior * h.reply[k - defend - 1].policy(average)[1]
                    }
                };
                lane.counts.resize(hero.len(), Outcome::default());
                lane.scratch
                    .count(hero, other, reach, &mut lane.counts, stop)
            })?;
        let lanes = &self.lanes;
        out.par_iter_mut()
            .with_min_len(512)
            .enumerate()
            .for_each(|(i, v)| {
                *v = Values::default();
                let chance = self.chance[seat][i];
                let mass = chance.total();
                if mass == 0. {
                    return;
                }
                let check = lanes[0].counts[i];
                let opening = if oop { chance } else { check };
                v.open_mass = opening.total() / mass;
                v.open[0] = check.equity() / mass;
                for (k, &bet) in bets.iter().take(defend).enumerate() {
                    let faced = lanes[1 + k].counts[i];
                    v.reply_mass[k] = faced.total() / mass;
                    v.call[k] =
                        ((1. + bet) * faced.win + 0.5 * faced.tie - bet * faced.loss) / mass;
                }
                for (k, &bet) in bets.iter().take(open).enumerate() {
                    // Anchor at showdown. Folding gains the pot against a
                    // better hand or half against a tie. Calls transfer the
                    // wager. A zero gain then stays exactly tied with a
                    // check back instead of creating a one-bit regret.
                    let call = lanes[1 + defend + k].counts[i];
                    let folds = (opening.loss - call.loss) + 0.5 * (opening.tie - call.tie);
                    let change = folds + bet * (call.win - call.loss);
                    v.open[k + 1] = (opening.equity() + change) / mass;
                }
                hands[seat][i].finish(v, bets.len(), oop, average);
            });
        (!stop.load(Ordering::Relaxed)).then_some(())
    }
}
