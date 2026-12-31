//! Sample the hidden cards around a pair of ranges. Draw the remaining
//! board before expanding the pair. The ordered runout probability has
//! the same denominator for every legal assignment. Do not normalize a
//! pair's mass until contributions from all draws have been added.

use super::{Board, Card};
use crate::table::{MAX_SEATS, external::Direct};

pub struct Deck<'a> {
    board: &'a Board,
    direct: Direct,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub(super) pair: [usize; 2],
    pub(super) cards: [Card; 5],
    pub(super) hands: [[Card; 2]; MAX_SEATS],
    pub(super) seats: usize,
    pub(super) weight: f64,
}

impl Board {
    /// Every legal private pair is integrated by one traversal.
    /// Earlier folds still leave unknown cards, even heads up.
    pub fn exact_river(&self) -> bool {
        self.cards.len() == 5 && self.line.game.stacks.len() == 2
    }

    pub fn deck(&self) -> Result<Deck<'_>, &'static str> {
        self.conditioned(&self.line.weights)
    }
    pub(super) fn conditioned(&self, weights: &[Vec<f64>]) -> Result<Deck<'_>, &'static str> {
        Ok(Deck {
            board: self,
            direct: Direct::physical(weights)?,
        })
    }
}

impl Deck<'_> {
    /// Omit two distinct seats. Other players include all folds.
    /// A proposal with no legal completion has zero contribution.
    /// Use a fresh proposal after it, without changing the batch size.
    pub fn draw(
        &self,
        pair: [usize; 2],
        seed: u64,
        proposal: u64,
    ) -> Result<Option<Draw>, &'static str> {
        let n = self.board.line.weights.len();
        let [a, b] = pair;
        if a == b || a >= n || b >= n {
            return Err("Choose two different seats at the table.");
        }
        let Some(d) = self.direct.partial(
            seed,
            proposal,
            self.board.cards(),
            (1 << a) | (1 << b),
            None,
        )?
        else {
            return Ok(None);
        };
        Ok(Some(Draw {
            pair,
            cards: d.board,
            hands: d.hands,
            seats: n,
            weight: d.weight,
        }))
    }
}

impl Draw {
    pub fn pair(&self) -> [usize; 2] {
        self.pair
    }
    pub fn runout(&self) -> [Card; 5] {
        self.cards
    }
    /// No hidden cards are assigned to the two players being integrated.
    pub fn hand(&self, seat: usize) -> Option<[Card; 2]> {
        (seat < self.seats && !self.pair.contains(&seat)).then(|| self.hands[seat])
    }
    /// Importance correction for the sampled players only. Compare
    /// weights within one fixed pair and board. Account separately for
    /// each integrated player's hand weight and all collisions.
    pub fn weight(&self) -> f64 {
        self.weight
    }
}
