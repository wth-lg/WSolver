mod river;
use super::{Card, Deck, N, TwoFolds, choose, duo, tri};
use rayon::ThreadPool;
pub use river::{IndexedPairs, Removal, RiverIndex};
use std::sync::atomic::{AtomicBool, Ordering};

/// Conditional card removal on the turn for four folded seats.
/// Only the 48 off-board cards and fold ranges enter this distribution.
/// Live hands and the river have not yet been drawn.
pub struct FourFolds {
    deck: Deck,
    covered: [Vec<f64>; 6],
    compatible: f64,
}

impl TwoFolds {
    /// Combine two pairs of folded seats without materializing the
    /// 377,348,994 possible eight-card unions. The output occupies <15 MiB.
    pub fn combine(
        &self,
        other: &Self,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<FourFolds>, &'static str> {
        if self.deck != other.deck {
            return Err("Use the same board for all four folded ranges.");
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let Some(mut five) = pool.install(|| included(self, other, stop)) else {
            return Ok(None);
        };
        let mut total = 0.;
        for x in &mut five {
            if !x.is_finite() || *x < -1e-12 {
                return Err("Unstable folded-card weights.");
            }
            *x = x.max(0.);
            total += *x;
        }
        total /= choose(8, 5) as f64;
        if !(1e-10..=1. + 1e-9).contains(&total) {
            return Err("The four folded hands overlap too much to calculate safely.");
        }
        for x in &mut five {
            *x /= total;
        }
        let four = marginal::<5>(&five);
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let three = marginal::<4>(&four);
        let two = marginal::<3>(&three);
        let one = marginal::<2>(&two);
        Ok(Some(FourFolds {
            deck: self.deck.clone(),
            covered: [vec![1.], one, two, three, four, five],
            compatible: total.min(1.),
        }))
    }
}

impl FourFolds {
    /// Probability that all listed cards are among the eight folded cards.
    pub fn held(&self, cards: &[Card]) -> Result<f64, &'static str> {
        let mut ids = self.deck.indices::<5>(cards)?;
        let row = &mut ids[..cards.len()];
        row.sort_unstable();
        let index: usize = row.iter().enumerate().map(|(i, &v)| choose(v, i + 1)).sum();
        Ok(self.covered[cards.len()][index].min(1.))
    }

    /// Joint probability of dealing four disjoint hands after removing
    /// the board and independently normalizing each of the four ranges.
    pub fn compatible(&self) -> f64 {
        self.compatible
    }
}

// Iterate unordered k-card sets in colexicographic order. Removing an
// element lowers the binomial index of all cards to its right.
fn each<const K: usize>(mut visit: impl FnMut([usize; K])) {
    let mut cards = std::array::from_fn(|i| i);
    loop {
        visit(cards);
        let Some(j) = (0..K).find(|&i| cards[i] + 1 < cards.get(i + 1).copied().unwrap_or(N))
        else {
            break;
        };
        cards[j] += 1;
        for (i, c) in cards[..j].iter_mut().enumerate() {
            *c = i;
        }
    }
}

fn without<const K: usize>(cards: [usize; K], index: usize) -> usize {
    let mut v = 0;
    for (i, &c) in cards.iter().enumerate() {
        if i != index {
            v += choose(c, if i < index { i + 1 } else { i });
        }
    }
    v
}

// Each folded union containing K-1 specified cards has 8-(K-1)
// remaining cards that extend it to a K-card inclusion event.
fn marginal<const K: usize>(big: &[f64]) -> Vec<f64> {
    let mut small = vec![0.; choose(N, K - 1)];
    let mut p = big.iter();
    each(|s: [usize; K]| {
        let x = *p.next().unwrap();
        for j in 0..K {
            small[without(s, j)] += x;
        }
    });
    for x in &mut small {
        *x /= (9 - K) as f64;
    }
    small
}

// W(A) is the sum over disjoint pairs of hands in a bundle whose
// four-card union contains A. Partition five required cards between the
// two bundles. Any shared extra card must be removed.
impl TwoFolds {
    #[inline]
    fn four_one(&self, other: &Self, [a, b, c, d]: [usize; 4], e: usize) -> f64 {
        let v = self.four[tri(a, b, c)][d];
        let plus = other.three[duo(e, a)][b]
            + other.three[duo(e, a)][c]
            + other.three[duo(e, a)][d]
            + other.three[duo(e, b)][c]
            + other.three[duo(e, b)][d]
            + other.three[duo(e, c)][d];
        let minus = other.four[tri(e, a, b)][c]
            + other.four[tri(e, a, b)][d]
            + other.four[tri(e, a, c)][d]
            + other.four[tri(e, b, c)][d];
        v * (other.one[e] - other.two[e][a] - other.two[e][b] - other.two[e][c] - other.two[e][d]
            + plus
            - minus)
    }
    #[inline]
    fn three_two(&self, y: &Self, [a, b, c]: [usize; 3], [d, e]: [usize; 2]) -> f64 {
        let x = &self.four[tri(a, b, c)];
        let extra = self.three[duo(a, b)][c] - x[d] - x[e];
        let w = &y.three[duo(d, e)];
        let i = &y.four[tri(d, e, a)];
        let j = &y.four[tri(d, e, b)];
        let k = &y.four[tri(d, e, c)];
        let pair = y.two[d][e] - w[a] - w[b] - w[c] + i[b] + i[c] + j[c];
        // With the five required cards assigned, the first bundle still
        // needs one card. Exclude it from the second bundle as well.
        let mut sums = [0.; 4];
        for base in (0..N).step_by(4) {
            for (lane, sum) in sums.iter_mut().enumerate() {
                let u = base + lane;
                *sum += x[u] * (w[u] - i[u] - j[u] - k[u]);
            }
        }
        extra * pair - sums.iter().sum::<f64>()
    }

    fn split(&self, y: &Self, [a, b, c, d, e]: [usize; 5]) -> f64 {
        self.four_one(y, [b, c, d, e], a)
            + self.four_one(y, [a, c, d, e], b)
            + self.four_one(y, [a, b, d, e], c)
            + self.four_one(y, [a, b, c, e], d)
            + self.four_one(y, [a, b, c, d], e)
            + self.three_two(y, [a, b, c], [d, e])
            + self.three_two(y, [a, b, d], [c, e])
            + self.three_two(y, [a, b, e], [c, d])
            + self.three_two(y, [a, c, d], [b, e])
            + self.three_two(y, [a, c, e], [b, d])
            + self.three_two(y, [a, d, e], [b, c])
            + self.three_two(y, [b, c, d], [a, e])
            + self.three_two(y, [b, c, e], [a, d])
            + self.three_two(y, [b, d, e], [a, c])
            + self.three_two(y, [c, d, e], [a, b])
    }
}
fn included(x: &TwoFolds, y: &TwoFolds, stop: &AtomicBool) -> Option<Vec<f64>> {
    use rayon::prelude::*;
    // Reserve the zero-weight slot used after exclusion.
    let mut out = Vec::with_capacity(choose(N, 5) + 1);
    out.resize(choose(N, 5), 0.);
    let mut runs = Vec::with_capacity(choose(N, 2));
    let mut left = out.as_mut_slice();
    for e in 4..N {
        for d in 3..e {
            let (part, rest) = left.split_at_mut(choose(d, 3));
            runs.push((d, e, part));
            left = rest;
        }
    }
    runs.into_par_iter().try_for_each(|(d, e, v)| {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        let mut it = v.iter_mut();
        for c in 2..d {
            for b in 1..c {
                for a in 0..b {
                    let t = [a, b, c, d, e];
                    *it.next().unwrap() = x.split(y, t) + y.split(x, t);
                }
            }
        }
        Some(())
    })?;
    Some(out)
}
