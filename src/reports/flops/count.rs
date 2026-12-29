use super::Hand;
use chop_solver::cards::Card;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const FLOPS: usize = 22_100;

// Count each f64 product exactly after multiplication. The two hand
// weights lie in [2^-149,1], so even the smallest product is normal, with
// exponent -298..=0. Bucket 52 adjacent exponents together. In each bucket
// the 53-bit significand shifts at most 51 bits. Even four copies of every
// legal deal fit in u128 (104 + 21 + 2 bits). Subtract blockers BEFORE
// rounding so the last tiny deal survives beside unit weights.
#[derive(Default)]
struct Tally {
    deals: usize,
    triples: [Vec<u128>; 6],
}

fn triangle(n: usize) -> usize {
    n * (n - 1) / 2
}

// C(c,3) + C(b,2) + a in the same order as the physical flops.
fn index(a: usize, b: usize, c: usize) -> usize {
    triangle(c) * (c - 2) / 3 + triangle(b) + a
}

impl Tally {
    fn record(&mut self, left: &Hand, right: &Hand) {
        let bits = (left.weight * right.weight).to_bits();
        let exponent = (bits >> 52) as usize - (1023 - 298);
        let mantissa = (bits & ((1 << 52) - 1)) | (1 << 52);
        let units = u128::from(mantissa) << (exponent % 52);
        let counts = &mut self.triples[exponent / 52];
        if counts.is_empty() {
            counts.resize(FLOPS, 0);
        }
        self.deals += 1;
        let [a, b] = left.cards;
        let [c, d] = right.cards;
        let mut cards = [a, b, c, d];
        cards.sort_unstable();
        let [a, b, c, d] = cards.map(usize::from);
        counts[index(a, b, c)] += units;
        counts[index(a, b, d)] += units;
        counts[index(a, c, d)] += units;
        counts[index(b, c, d)] += units;
    }

    fn merge(mut self, other: Self) -> Self {
        self.deals += other.deals;
        for (dst, src) in self.triples.iter_mut().zip(other.triples) {
            if dst.is_empty() {
                *dst = src;
            } else {
                for (x, y) in dst.iter_mut().zip(src) {
                    *x += y;
                }
            }
        }
        self
    }
}

pub(super) struct Counts {
    pub deals: usize,
    pub mass: f64,
    pub live: Vec<f64>,
}

pub(super) fn count(
    hands: &[Vec<Hand>; 2],
    boards: &[[Card; 3]],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Counts>, String> {
    // At most eight private histograms, each under 2.1 MiB even at full skew.
    let [left, right] = hands;
    let chunks = threads.clamp(1, 8);
    let parts: Option<Vec<_>> = crate::pool(threads, &mut None)?.install(|| {
        left.par_chunks(left.len().div_ceil(chunks))
            .map(|chunk| {
                let mut tally = Tally::default();
                for a in chunk {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    for b in right {
                        if a.mask & b.mask == 0 {
                            tally.record(a, b);
                        }
                    }
                }
                Some(tally)
            })
            .collect()
    });
    let Some(tally) = parts.and_then(|v| v.into_iter().reduce(Tally::merge)) else {
        return Ok(None);
    };
    if tally.deals == 0 {
        return Err("No deal gives the two players four distinct cards.".into());
    }
    let mut result = Counts {
        deals: tally.deals,
        mass: 0.,
        live: vec![0.; FLOPS],
    };
    for (bucket, triples) in tally.triples.iter().enumerate() {
        if triples.is_empty() {
            continue;
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        // A deal contributes four triples. Each card occurs in three of
        // them and each pair in two, so recover all lower-order counts.
        let mut singles = [0_u128; 52];
        let mut pairs = [[0_u128; 52]; 52];
        for (cards, &n) in boards.iter().zip(triples) {
            let [a, b, c] = cards.map(usize::from);
            for i in [a, b, c] {
                singles[i] += n;
            }
            pairs[a][b] += n;
            pairs[a][c] += n;
            pairs[b][c] += n;
        }
        let total = triples.iter().sum::<u128>() / 4;
        let scale = 2_f64.powi(52 * bucket as i32 - 298 - 52);
        result.mass += total as f64 * scale;
        for ((cards, &n), live) in boards.iter().zip(triples).zip(&mut result.live) {
            let [a, b, c] = cards.map(usize::from);
            let compatible = total + pairs[a][b] / 2 + pairs[a][c] / 2 + pairs[b][c] / 2
                - singles[a] / 3
                - singles[b] / 3
                - singles[c] / 3
                - n;
            *live += compatible as f64 * scale;
        }
    }
    Ok(Some(result))
}
