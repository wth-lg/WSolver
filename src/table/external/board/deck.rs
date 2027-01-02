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
    /// Public finishes before private card removal. With no betting on
    /// later streets, both orders of a turn and river give the same
    /// showdown. Count each legal combination once, then weight by
    /// compatible hand mass. Do not use this for a turn betting tree.
    pub fn checkdowns(&self) -> Vec<[Card; 5]> {
        let known = &self.cards;
        let mut board = [0; 5];
        board[..known.len()].copy_from_slice(known);
        let mut runouts = Vec::new();
        match known.len() {
            3 => {
                for a in 0..52 {
                    if known.contains(&a) {
                        continue;
                    }
                    for b in 0..a {
                        if known.contains(&b) {
                            continue;
                        }
                        board[3] = a;
                        board[4] = b;
                        runouts.push(board);
                    }
                }
            }
            4 => {
                for r in 0..52 {
                    if !known.contains(&r) {
                        board[4] = r;
                        runouts.push(board);
                    }
                }
            }
            _ => runouts.push(board),
        }
        runouts
    }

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
    pub(super) fn duel(pair: [usize; 2], cards: [Card; 5]) -> Self {
        debug_assert!(pair == [0, 1] || pair == [1, 0]);
        Self {
            pair,
            cards,
            hands: [[0; 2]; MAX_SEATS],
            seats: 2,
            weight: 1.,
        }
    }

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
