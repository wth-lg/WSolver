//! Conditional on one draw, both free players use the same list of
//! legal physical hands. Sort once, then sweep ranks in tie groups.
//! Subtract mass sharing either private card and add the exact pair
//! back once. No array indexed by a pair of private hands is needed.

use super::{Card, Draw};
use crate::table::deals::rank_on_board;
use chop_solver::equity::{COMBOS, combo_cards};

#[derive(Clone, Copy)]
pub(super) struct Hand {
    pub id: u16,
    cards: [Card; 2],
    rank: u32,
}

/// Private hand order for one common runout and one assignment of
/// all other players. Use only with the draw that produced it.
pub struct Ranks<'a> {
    draw: &'a Draw,
    hands: Vec<Hand>,
}

impl Draw {
    pub fn ranks(&self) -> Ranks<'_> {
        let mut mask = 0u64;
        for c in self.cards {
            mask |= 1 << c;
        }
        for i in 0..self.seats {
            if let Some([a, b]) = self.hand(i) {
                mask |= (1 << a) | (1 << b);
            }
        }
        let value = rank_on_board(&self.cards);
        let mut hands = Vec::with_capacity(1081);
        for i in 0..COMBOS {
            let cards @ [a, b] = combo_cards(i);
            if mask & ((1 << a) | (1 << b)) == 0 {
                hands.push(Hand {
                    id: i as u16,
                    cards,
                    rank: value(cards),
                });
            }
        }
        hands.sort_unstable_by_key(|h| h.rank);
        Ranks { draw: self, hands }
    }
}

/// Weights relative to a particular private hand. Excludes blockers
/// and the draw's importance factor. Higher ranks win.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Opponents {
    pub total: f64,
    pub weaker: f64,
    pub tied: f64,
}

#[derive(Clone, Copy, Default)]
struct Mass {
    value: f64,
    count: i32,
}

impl Mass {
    fn add(&mut self, w: f64) {
        self.value += w;
        self.count += i32::from(w > 0.);
    }
}

struct Sums {
    total: Mass,
    card: [Mass; 52],
}

impl Sums {
    fn empty() -> Self {
        Self {
            total: Mass::default(),
            card: [Mass::default(); 52],
        }
    }
    fn include(&mut self, h: Hand, w: f64) {
        self.total.add(w);
        for c in h.cards {
            self.card[c as usize].add(w);
        }
    }
    fn except(&self, h: Hand, same: f64) -> f64 {
        let [a, b] = h.cards.map(|c| self.card[c as usize]);
        if self.total.count + i32::from(same > 0.) == a.count + b.count {
            // Do not turn cancellation noise into a phantom opponent.
            return 0.;
        }
        (self.total.value - a.value - b.value + same).max(0.)
    }
}

pub(super) fn validate(weights: &[f64]) -> Result<(), &'static str> {
    if weights.len() != COMBOS || weights.iter().any(|w| !(0.0..=1.).contains(w)) {
        return Err("Use one weight between zero and one per physical hand.");
    }
    Ok(())
}

impl<'a> Ranks<'a> {
    pub fn draw(&self) -> &'a Draw {
        self.draw
    }
    /// In order of increasing strength. The integers are physical
    /// combination indices, and exclude all cards taken by this draw.
    pub fn ordered(&self) -> impl ExactSizeIterator<Item = (usize, u32)> + '_ {
        self.hands.iter().map(|h| (usize::from(h.id), h.rank))
    }
    /// One output per combination. Blocked hands have all zeros.
    pub fn compare(&self, weights: &[f64]) -> Result<Vec<Opponents>, &'static str> {
        validate(weights)?;
        let mut out = vec![Opponents::default(); COMBOS];
        self.sweep(weights, true, |i, _, m| out[i] = m);
        Ok(out)
    }
    pub(super) fn sweep(
        &self,
        w: &[f64],
        compare: bool,
        mut visit: impl FnMut(usize, u32, Opponents),
    ) {
        let mut all = Sums::empty();
        for &h in &self.hands {
            all.include(h, w[h.id as usize]);
        }
        if !compare {
            for &h in &self.hands {
                let i = h.id as usize;
                visit(
                    i,
                    h.rank,
                    Opponents {
                        total: all.except(h, w[i]),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        let mut less = Sums::empty();
        for group in self.hands.chunk_by(|x, y| x.rank == y.rank) {
            let mut tied = Sums::empty();
            for &h in group {
                tied.include(h, w[h.id as usize]);
            }
            for &h in group {
                let i = h.id as usize;
                let total = all.except(h, w[i]);
                let weaker = less.except(h, 0.).min(total);
                let tied = tied.except(h, w[i]).min(total - weaker);
                visit(
                    i,
                    h.rank,
                    Opponents {
                        total,
                        weaker,
                        tied,
                    },
                );
            }
            for &h in group {
                less.include(h, w[h.id as usize]);
            }
        }
    }
}
