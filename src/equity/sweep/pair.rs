//! Two exact reach bands share a rank walk. Lane zero holds the higher band.
use super::{Board, CARD_SLOTS, Hand, Pay};

type Pair = [f64; 2];

#[derive(Clone, Copy)]
struct Sums {
    card: [Pair; CARD_SLOTS],
}

const _: () = assert!(size_of::<[(Sums, Pair); 3]>() <= Board::SCRATCH_BYTES);

#[inline(always)]
fn split(weight: f32, pivot: u32) -> Pair {
    let mut lanes = [0.; 2];
    let lane = usize::from(weight.to_bits() < pivot);
    lanes[lane] = if weight == 0. { 0. } else { f64::from(weight) };
    lanes
}

#[inline(always)]
fn add(a: Pair, b: Pair) -> Pair {
    [a[0] + b[0], a[1] + b[1]]
}

impl Sums {
    #[inline(always)]
    fn record(&mut self, h: &Hand, reach: &[f32], pivot: u32) -> Pair {
        let weight = reach[h.row as usize];
        if weight == 0. {
            return [0.; 2];
        }
        let mass = split(weight, pivot);
        for c in h.blockers() {
            self.card[c] = add(self.card[c], mass);
        }
        mass
    }

    #[inline(always)]
    fn available(&self, total: Pair, h: &Hand, twin: Pair) -> Pair {
        let [a, b] = h.blockers();
        let gross = add(total, twin);
        let blocked = add(self.card[a], self.card[b]);
        [gross[0] - blocked[0], gross[1] - blocked[1]]
    }
}

impl Board {
    #[inline(never)]
    pub(super) fn two_bands<T: Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        pay: Pay,
        pivot: u32,
        out: &mut [T],
        (zero, mut cast): (T, impl FnMut(usize, f64, Pair) -> T),
    ) {
        let mut us = &self.hands[hero][..];
        let mut them = &self.hands[1 - hero][..];
        if us.len() != out.len() {
            out.fill(zero);
        }

        let mut below = Sums {
            card: [[0.; 2]; CARD_SLOTS],
        };
        let mut through = below;
        let mut all = below;
        let mut total = [0.; 2];
        if pay.loss != 0. {
            for h in them {
                total = add(total, all.record(h, reach, pivot));
            }
        }
        let mut showdown = |h: &Hand, wins: Pair, unbeaten: Pair, twin: Pair| {
            let available = if pay.loss == 0. {
                unbeaten
            } else {
                all.available(total, h, twin)
            };
            let value = |i: usize| {
                wins[i] * pay.win
                    + (unbeaten[i] - wins[i]) * pay.tie
                    + (available[i] - unbeaten[i]) * pay.loss
            };
            // Match skewed's positive-zero accumulator and single final cast.
            out[h.row as usize] = cast(h.row as usize, (0. + value(0)) + value(1), available);
        };

        let mut through_total = [0.; 2];
        for counts in &self.tiers {
            let (ours, rest) = us.split_at(counts[hero] as usize);
            us = rest;
            let (opps, rest) = them.split_at(counts[1 - hero] as usize);
            them = rest;
            let below_total = through_total;
            for h in opps {
                through_total = add(through_total, through.record(h, reach, pivot));
            }
            if through_total == below_total {
                for h in ours {
                    let wins = below.available(below_total, h, [0.; 2]);
                    showdown(h, wins, wins, [0.; 2]);
                }
                continue;
            }
            for h in ours {
                let twin = split(*reach.get(h.twin as usize).unwrap_or(&0.), pivot);
                let wins = below.available(below_total, h, [0.; 2]);
                let unbeaten = through.available(through_total, h, twin);
                showdown(h, wins, unbeaten, twin);
            }
            for h in opps {
                for c in h.blockers() {
                    below.card[c] = through.card[c];
                }
            }
        }
    }
}
