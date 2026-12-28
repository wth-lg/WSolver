//! Shared river outcomes for a known player and flop. No action in this
//! preset can depend on the turn or river. The three fixed folds integrate
//! out because every remaining deal admits the same number of assignments
//! to those seats. A button or blind who chooses to fold must still be dealt
//! in. Their choice can depend on their cards.

use super::{Card, Observation, Sample, evaluate::STACK};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

const PAIRS: usize = 47 * 46 / 2;
const WORDS: usize = PAIRS.div_ceil(64);
type Boards = [[u64; WORDS]; 3];

/// Fix two private cards and the three board cards. Each opposing holding
/// groups all legal runouts by how it ranks against the fixed hand. This
/// takes about 431 KiB for the bit sets, independently of the strategy.
pub struct Runouts {
    hand: [Card; 2],
    flop: [Card; 3],
    pairs: Vec<[Card; 2]>,
    ranks: Vec<Boards>,
}

impl Runouts {
    /// Unordered turn-river pairs given all three late positions' hands.
    pub const RIVERS: u16 = 43 * 42 / 2;

    /// Use a private pool. Cancellation discards the whole table.
    pub fn new(
        hand: [Card; 2],
        flop: [Card; 3],
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if Observation::from_cards(hand, Some(flop)).is_none() {
            return Err("Choose five different cards for your hand and the flop.".into());
        }
        if !(1..=16).contains(&threads) {
            return Err("Choose 1–16 workers.".into());
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let free = |c: &Card| !hand.contains(c) && !flop.contains(c);
        let mut pairs = Vec::with_capacity(PAIRS);
        for a in (0..52).filter(free) {
            for b in (a + 1..52).filter(free) {
                pairs.push([a, b]);
            }
        }
        let mut ranks = vec![[[0; WORDS]; 3]; PAIRS];
        let done: Option<()> = pool.install(|| {
            ranks
                .par_iter_mut()
                .zip(&pairs)
                .try_for_each(|(out, &other)| {
                    if cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    let [a, b, c] = flop;
                    for (i, &[turn, river]) in pairs.iter().enumerate() {
                        if other.contains(&turn) || other.contains(&river) {
                            continue;
                        }
                        let result = Sample::score([a, b, c, turn, river], &[hand, other]);
                        let rank = result.ranks();
                        let group = match rank[1].cmp(&rank[0]) {
                            std::cmp::Ordering::Less => 0,
                            std::cmp::Ordering::Equal => 1,
                            std::cmp::Ordering::Greater => 2,
                        };
                        out[group][i / 64] |= 1 << (i % 64);
                    }
                    Some(())
                })
        });
        if done.is_none() || cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        Ok(Some(Self {
            hand,
            flop,
            pairs,
            ranks,
        }))
    }

    pub fn hand(&self) -> [Card; 2] {
        self.hand
    }
    pub fn flop(&self) -> [Card; 3] {
        self.flop
    }

    /// The 1,081 possible opposing holdings in ascending card order.
    pub fn pairs(&self) -> &[[Card; 2]] {
        &self.pairs
    }

    /// Use indices into [Self::pairs]. Rows describe the first opponent,
    /// columns the second. On each axis 0 loses to the fixed hand, 1 ties
    /// it, 2 beats it. The counts sum to [Self::RIVERS] for disjoint hands.
    /// Overlapping hands or invalid indices have no joint distribution.
    pub fn counts(&self, first: usize, second: usize) -> Option<[[u16; 3]; 3]> {
        let a = self.pairs.get(first)?;
        let [x, y] = *self.pairs.get(second)?;
        if a.contains(&x) || a.contains(&y) {
            return None;
        }
        // The same bit denotes the same physical runout in both tables.
        // An intersection also removes boards blocked by either holding.
        let p = &self.ranks[first];
        let q = &self.ranks[second];
        Some(std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                p[i].iter()
                    .zip(&q[j])
                    .map(|(u, v)| (u & v).count_ones() as u16)
                    .sum()
            })
        }))
    }
}
