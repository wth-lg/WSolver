//! Map two disjoint live hands and a river to the slot used by
//! Removal::free. Indices depend on deck position, never on board rank,
//! player, preflop range or probabilities. Reuse one map across turns.
use super::{AtomicBool, Card, Ordering, Removal, choose};
use rayon::{ThreadPool, prelude::*};
use std::sync::Arc;
const WIDTH: usize = choose(47, 2);
const SIZE: usize = WIDTH * WIDTH;
const SETS: usize = choose(48, 5);

const fn pair(i: usize, j: usize) -> usize {
    choose(j, 2) + i
}

/// A shared set of pair indices for all possible rivers on the turn.
pub struct RiverIndex(Vec<Arc<Vec<u32>>>);
impl RiverIndex {
    pub const BYTES: usize = 48 * SIZE * size_of::<u32>();
    pub fn build(
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Self>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if limit < Self::BYTES {
            return Err("The shared river indices exceed the selected limit.");
        }
        let maps = pool.install(|| {
            (0..48)
                .into_par_iter()
                .map(|r| Self::one(r, stop))
                .collect::<Result<Vec<_>, _>>()
        })?;
        Ok(maps.into_iter().collect::<Option<Vec<_>>>().map(Self))
    }
    fn one(r: usize, stop: &AtomicBool) -> Result<Option<Arc<Vec<u32>>>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut table = Vec::new();
        table
            .try_reserve_exact(SIZE)
            .map_err(|_| "Could not reserve the shared removal indices.")?;
        // Overlapping hands are never dealt. They keep the zero slot.
        table.resize(SIZE, SETS as u32);
        // Insert the river at its proper position among four live
        // cards. Their set has six ordered partitions into two pairs.
        let expand = |i: usize| i + usize::from(i >= r);
        for d in 3..47 {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            for c in 2..d {
                for b in 1..c {
                    for a in 0..b {
                        let four = [expand(a), expand(b), expand(c), expand(d)];
                        let mut w = choose(r, 1 + four.partition_point(|&e| e < r));
                        for (i, x) in four.into_iter().enumerate() {
                            w += choose(x, i + 1 + usize::from(x > r));
                        }
                        for (i, j) in [
                            (pair(a, b), pair(c, d)),
                            (pair(a, c), pair(b, d)),
                            (pair(a, d), pair(b, c)),
                        ] {
                            table[i * WIDTH + j] = w as u32;
                            table[j * WIDTH + i] = w as u32;
                        }
                    }
                }
            }
        }
        Ok(Some(Arc::new(table)))
    }

    /// Keep the original order of each range. Supply hands that do
    /// not contain public cards. Hands in opposite ranges may overlap.
    pub fn order<I>(
        &self,
        removal: &Arc<Removal>,
        river: Card,
        ranges: [I; 2],
    ) -> Result<IndexedPairs, &'static str>
    where
        I: IntoIterator<Item = [Card; 2]>,
    {
        let r = removal.deck.indices::<1>(&[river])?[0];
        let shrink = |i: usize| i - usize::from(i > r);
        let prepare = |row: I| {
            let row = row.into_iter();
            let mut hands = Vec::with_capacity(row.size_hint().0.min(WIDTH));
            for hand in row {
                let [i, j] = removal.deck.indices(&hand)?;
                if i == r || j == r {
                    return Err("A live hand contains the river.");
                }
                if hands.len() == WIDTH {
                    return Err("Too many pairs for one river.");
                }
                hands.push(pair(shrink(i.min(j)), shrink(i.max(j))) as u16);
            }
            Ok(hands)
        };
        let [left, right] = ranges;
        Ok(IndexedPairs {
            weights: Arc::clone(removal),
            map: Arc::clone(&self.0[r]),
            hands: [prepare(left)?, prepare(right)?],
        })
    }
}

/// Each hand needs just its index among the 1,081 pairs off this board.
/// The folded-card probabilities and the index table remain shared.
pub struct IndexedPairs {
    weights: Arc<Removal>,
    map: Arc<Vec<u32>>,
    hands: [Vec<u16>; 2],
}

impl IndexedPairs {
    // Materialize a small contiguous block of rows for the current
    // river. Multiply in f64, exactly as in the direct construction.
    pub(in crate::table) fn fill(&self, side: usize, start: usize, scale: f64, out: &mut [f64]) {
        let other = &self.hands[1 - side];
        let data = &self.weights.available[5];
        for (&i, row) in self.hands[side][start..]
            .iter()
            .zip(out.chunks_exact_mut(other.len()))
        {
            let src = &self.map[i as usize * WIDTH..][..WIDTH];
            for (v, &j) in row.iter_mut().zip(other) {
                *v = data[src[j as usize] as usize] * scale;
            }
        }
    }

    /// Probability that the folded players avoid all five specified
    /// cards. A collision between the two live hands has weight zero.
    pub fn weight(&self, side: usize, own: usize, other: usize) -> Option<f64> {
        let x = *self.hands.get(side)?.get(own)? as usize;
        let y = *self.hands[1 - side].get(other)? as usize;
        Some(self.weights.available[5][self.map[x * WIDTH + y] as usize])
    }
}
