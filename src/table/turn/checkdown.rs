//! If all river action is forced, chance can be integrated once. Do not
//! use a single showdown equity for split and unsplit pots. An odd tick
//! goes to the first player on a tie.
use super::{AtomicBool, Ordering, Plan, ThreadPool, sweep::Work};
use rayon::prelude::*;

type Odds = [f64; 3];

pub(super) fn cache_bytes(chance: &super::Chance) -> usize {
    let [x, y] = chance.hands();
    x.len() * y.len() * size_of::<Odds>() * 2
}

pub(super) struct Cache([Vec<Odds>; 2]);

impl Cache {
    pub fn bytes(&self) -> usize {
        (self.0[0].len() + self.0[1].len()) * size_of::<Odds>()
    }

    pub fn prices(&self, p: &Plan, side: usize, w: &mut Work, pool: &ThreadPool) {
        let n = p.cards.chance.hands[side].len();
        let m = p.cards.chance.hands[1 - side].len();
        w.values.fill(0.);
        for end in &p.pay[side] {
            let opp = &w.reach[1 - side][end.node * m..(end.node + 1) * m];
            let out = &mut w.values[end.node * n..(end.node + 1) * n];
            let [win, tie, loss] = end.amounts;
            let price = |row: &[Odds]| {
                row.iter()
                    .zip(opp)
                    .map(|(&[x, y, z], v)| v * (x * win + y * tie + z * loss))
                    .sum::<f64>()
            };
            if n * m < 65536 {
                for (value, row) in out.iter_mut().zip(self.0[side].chunks_exact(m)) {
                    *value = price(row);
                }
            } else {
                pool.install(|| {
                    out.par_iter_mut()
                        .zip(self.0[side].par_chunks_exact(m))
                        .with_min_len(16)
                        .for_each(|(value, row)| *value = price(row))
                });
            }
        }
    }
}

impl Plan {
    /// Additional storage for win, tie and loss weights in both seating orders.
    pub fn checkdown_bytes(&self) -> Result<usize, &'static str> {
        if self.river != 0 {
            return Err("The river contains decisions. Keep the individual card strategies.");
        }
        Ok(cache_bytes(&self.cards.chance))
    }

    /// Cache the forced runout before training. The original card tables are
    /// still shareable with another plan that permits river betting.
    pub fn cache_checkdown(
        mut self,
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let bytes = self.checkdown_bytes()?;
        if bytes > limit {
            return Err("The checkdown table exceeds the cache budget.");
        }
        if self.cache.is_some() {
            return Ok(Some(self));
        }
        let [a, b] = self.cards.chance.hands();
        let (n, m) = (a.len(), b.len());
        let mut left = vec![[0.; 3]; n * m];
        let rivers = &self.cards.rivers;
        // Gather the sorted index for each first-seat hand once per board.
        let index: Vec<_> = rivers
            .iter()
            .map(|r| {
                let mut order = vec![None; n];
                for (i, h) in r.order[0].iter().enumerate() {
                    order[h.index] = Some(i);
                }
                order
            })
            .collect();
        let done = pool.install(|| {
            left.par_chunks_exact_mut(m).enumerate().all(|(i, row)| {
                if stop.load(Ordering::Relaxed) {
                    return false;
                }
                for (r, key) in rivers.iter().zip(&index) {
                    let Some(k) = key[i] else { continue };
                    let hand = r.order[0][k];
                    let other = &r.order[1];
                    let w = r.row(0, k, [a, b]);
                    for (j, (h, p)) in other.iter().zip(w).enumerate() {
                        let outcome = usize::from(j >= hand.win) + usize::from(j >= hand.tie);
                        row[h.index][outcome] += p;
                    }
                }
                true
            })
        });
        if !done {
            return Ok(None);
        }
        let mut right = vec![[0.; 3]; m * n];
        pool.install(|| {
            right
                .par_chunks_exact_mut(n)
                .enumerate()
                .for_each(|(j, row)| {
                    let factor = b[j].weight / b[j].probability;
                    for (i, h) in row.iter_mut().enumerate() {
                        let [x, y, z] = left[i * m + j];
                        let scale = factor * a[i].weight;
                        *h = [z * scale, y * scale, x * scale];
                    }
                });
            left.par_chunks_exact_mut(m)
                .enumerate()
                .for_each(|(i, row)| {
                    let factor = a[i].weight / a[i].probability;
                    for (h, v) in row.iter_mut().zip(b) {
                        let scale = factor * v.weight;
                        for w in h {
                            *w *= scale;
                        }
                    }
                });
        });
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.cache = Some(Cache([left, right]));
        Ok(Some(self))
    }
}
