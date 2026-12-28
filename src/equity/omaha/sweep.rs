//! A sorted prefix of opposing hands, indexed by all its 0–3 card subsets.
//! The four-card intersection is the identical hand in the tied tier.

use super::{Combo, Outcome};
use chop_solver::cards::Card;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug)]
pub(super) struct Ranked {
    pub hand: Combo,
    pub rank: u32,
    pub held: u64,
}

pub(super) fn sort(hands: &mut [Ranked]) {
    hands.par_sort_unstable_by_key(|a| (a.rank, a.hand.cards));
}

#[derive(Default)]
pub(super) struct Scratch {
    all: Sums,
    prefix: Sums,
    entries: Vec<(u32, [Card; 4], u128)>,
    wins: Vec<u128>,
}

// Subtracting nearly equal floating-point sums can erase the only legal
// opponent. Group positive f64 weights <= 1 by 52 adjacent exponents. Within
// each group the significands align exactly in at most 104 bits. Even the
// sum of 8 buckets of 178,365 weights fits in u128 (104 + 18 + 3 bits).
fn split(weight: f64) -> (u32, u128) {
    let bits = weight.to_bits();
    let exp = (bits >> 52) as u32;
    let power = 1023 - exp.max(1);
    let mantissa = (bits & ((1 << 52) - 1)) | (u64::from(exp != 0) << 52);
    (power / 52, u128::from(mantissa) << (51 - power % 52))
}

#[derive(Default)]
struct Sums(Vec<u128>);

fn subsets([a, b, c, d]: [Card; 4]) -> ([usize; 7], [usize; 8]) {
    // parse_range stores each holding in descending card order.
    let [a, b, c, d] = [a, b, c, d].map(usize::from);
    let two = |x: usize| x * (x - 1) / 2;
    let three = |x: usize| x * (x - 1) * (x - 2) / 6;
    let pair = |x, y| 53 + two(x) + y;
    let triple = |x, y, z| 53 + 1326 + three(x) + two(y) + z;
    (
        [
            0,
            pair(a, b),
            pair(a, c),
            pair(a, d),
            pair(b, c),
            pair(b, d),
            pair(c, d),
        ],
        [
            1 + a,
            1 + b,
            1 + c,
            1 + d,
            triple(a, b, c),
            triple(a, b, d),
            triple(a, c, d),
            triple(b, c, d),
        ],
    )
}

impl Sums {
    fn reset(&mut self) {
        if self.0.is_empty() {
            self.0 = vec![0; 1 + 52 + 1326 + 22100];
        } else {
            self.0.fill(0);
        }
    }

    fn add(&mut self, cards: [Card; 4], units: u128) {
        let (even, odd) = subsets(cards);
        for i in even.into_iter().chain(odd) {
            self.0[i] += units;
        }
    }

    fn disjoint(&self, cards: [Card; 4], identical: u128) -> u128 {
        let (even, odd) = subsets(cards);
        identical + even.map(|i| self.0[i]).iter().sum::<u128>()
            - odd.map(|i| self.0[i]).iter().sum::<u128>()
    }
}

impl Scratch {
    /// For each hero in (rank, cards) order, sum opponent reach by
    /// showdown outcome. Both ranges must be sorted and deduplicated.
    /// Reach is a stable probability per opposing hand, indexed in that
    /// same order. Each task owns its scratch across repeated passes.
    pub(super) fn count(
        &mut self,
        hero: &[Ranked],
        opponents: &[Ranked],
        reach: impl Fn(usize) -> f64,
        out: &mut [Outcome],
        stop: &AtomicBool,
    ) -> Option<()> {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        assert_eq!(hero.len(), out.len());
        out.fill(Outcome::default());
        let mut bands = 0u32;
        for i in 0..opponents.len() {
            let weight = reach(i);
            debug_assert!((0.0..=1.0).contains(&weight));
            if weight > 0. {
                bands |= 1 << split(weight).0;
            }
        }
        let Self {
            all,
            prefix,
            entries,
            wins,
        } = self;
        entries.clear();
        entries.reserve(opponents.len());
        while bands != 0 {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let band = bands.trailing_zeros();
            bands &= bands - 1;
            // Apply 2^(-103 - 52*band) in two steps. One scale would underflow.
            let scale = 2f64.powi(-52 * band as i32);
            let value = |units: u128| (units as f64 * 2f64.powi(-103)) * scale;
            all.reset();
            prefix.reset();
            entries.clear();
            for (i, b) in opponents.iter().enumerate() {
                let weight = reach(i);
                if weight == 0. {
                    continue;
                }
                let (group, units) = split(weight);
                if band == group {
                    all.add(b.hand.cards, units);
                    entries.push((b.rank, b.hand.cards, units));
                }
            }
            let mut pos = 0;
            let mut rows = &mut *out;
            for tier in hero.chunk_by(|a, b| a.rank == b.rank) {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                let rank = tier[0].rank;
                while pos < entries.len() && entries[pos].0 < rank {
                    let (_, cards, units) = entries[pos];
                    prefix.add(cards, units);
                    pos += 1;
                }
                // A strictly weaker opponent can never have the identical cards.
                wins.clear();
                wins.extend(tier.iter().map(|a| prefix.disjoint(a.hand.cards, 0)));
                let mut twin = pos;
                while pos < entries.len() && entries[pos].0 == rank {
                    let (_, cards, units) = entries[pos];
                    prefix.add(cards, units);
                    pos += 1;
                }
                let (current, rest) = rows.split_at_mut(tier.len());
                rows = rest;
                for ((a, &win), row) in tier.iter().zip(wins.iter()).zip(current) {
                    let cards = a.hand.cards;
                    while twin < pos && entries[twin].1 < cards {
                        twin += 1;
                    }
                    let identical = if twin < pos && entries[twin].1 == cards {
                        entries[twin].2
                    } else {
                        0
                    };
                    let through = prefix.disjoint(cards, identical);
                    let total = all.disjoint(cards, identical);
                    row.win += value(win);
                    row.tie += value(through - win);
                    row.loss += value(total - through);
                }
            }
        }
        Some(())
    }
}
