//! Immediate straight and flush completions in PLO4, before seeing an
//! opponent's cards. A completion need not win or even be the best five
//! available to the holder. There is no probability model here.

use super::{Board, Made, five, mask};
use crate::equity::omaha::Category::{Flush, Straight, StraightFlush};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_index},
};

/// Each bit is a next public card in the usual card-id order. Combine
/// with bitwise OR before counting to avoid double-counting the same card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Draws {
    pub straight: u64,
    pub flush: u64,
    /// Cards making a straight at the absolute top rank on the new board.
    pub nut_straight: u64,
    /// Cards making a flush at the absolute top rank on the new board.
    pub nut_flush: u64,
}

impl Draws {
    fn add(&mut self, bit: u64, rank: u32, top: bool) {
        let kind = rank >> 20;
        if kind == Straight as u32 || kind == StraightFlush as u32 {
            self.straight |= bit;
            if top {
                self.nut_straight |= bit;
            }
        }
        if kind == Flush as u32 || kind == StraightFlush as u32 {
            self.flush |= bit;
            if top {
                self.nut_flush |= bit;
            }
        }
    }
}

/// Compute the effect of dealing a single card once per private pair.
/// The table is useful when inspecting many hands on the same board.
pub struct DrawTable<'a> {
    board: &'a Board,
    pairs: Vec<Draws>,
}

impl Board {
    pub fn draws(&self) -> DrawTable<'_> {
        let mut table = DrawTable {
            board: self,
            pairs: Vec::new(),
        };
        if self.cards.len() == 5 {
            return table;
        }
        table.pairs.resize(COMBOS, Draws::default());
        let dead = mask(&self.cards);
        let mut top = Vec::new();
        for next in 0..52 {
            let bit = 1 << next;
            if bit & dead != 0 {
                continue;
            }
            top.clear();
            let mut high = 0;
            for pair in &self.ordered {
                if pair.blocked(bit) {
                    continue;
                }
                let [a, b] = pair.cards;
                let index = combo_index(a, b);
                // Triples without 'next' were already ranked on the board.
                let mut best = pair.rank;
                for i in 1..self.cards.len() {
                    for &x in &self.cards[..i] {
                        let rank = five::strength([a, b, x, self.cards[i], next]);
                        table.pairs[index].add(bit, rank, false);
                        best = best.max(rank);
                    }
                }
                if best > high {
                    top.clear();
                    high = best;
                }
                if best == high {
                    top.push(index);
                }
            }
            for &index in &top {
                table.pairs[index].add(bit, high, true);
            }
        }
        table
    }
}

impl DrawTable<'_> {
    /// Skip patterns that cannot improve the current hand type. A made
    /// straight can still draw to a flush. Flush and straight redraws to
    /// a higher hand of the same type are outside these counts.
    pub fn inspect(&self, hand: [Card; 4]) -> Result<(Made, Draws), String> {
        let made = self.board.inspect(hand)?;
        let mut draws = Draws::default();
        let kind = made.best.category as u32;
        if self.pairs.is_empty() || kind >= Flush as u32 {
            return Ok((made, draws));
        }
        let live = !mask(&hand);
        for (i, &a) in hand.iter().enumerate() {
            for &b in &hand[..i] {
                let p = self.pairs[combo_index(a, b)];
                if kind < Straight as u32 {
                    draws.straight |= p.straight & live;
                    draws.nut_straight |= p.nut_straight & live;
                }
                draws.flush |= p.flush & live;
                draws.nut_flush |= p.nut_flush & live;
            }
        }
        Ok((made, draws))
    }
}

/// One actual next card. A hand that is unbeatable on a turn can still
/// lose after the river. This says nothing about the opponent's range.
#[derive(Clone, Copy, Debug)]
pub struct Completion {
    pub card: Card,
    pub straight: bool,
    pub flush: bool,
    /// Best five and strongest physically possible reply on the new board.
    pub made: Made,
}

impl DrawTable<'_> {
    /// Explain a single selected hand after filtering the full range. The
    /// straight and flush flags may both be true, including when a different
    /// combination of two private cards is needed for each type.
    pub fn completions(&self, hand: [Card; 4]) -> Result<Vec<Completion>, String> {
        let (_, draws) = self.inspect(hand)?;
        let mut cards = draws.straight | draws.flush;
        let mut out = Vec::with_capacity(cards.count_ones() as usize);
        let mut public = self.board.cards.clone();
        while cards != 0 {
            let card = cards.trailing_zeros() as Card;
            let bit = 1 << card;
            cards &= cards - 1;
            public.push(card);
            let made = Board::new(&public)?.inspect(hand)?;
            out.push(Completion {
                card,
                straight: draws.straight & bit != 0,
                flush: draws.flush & bit != 0,
                made,
            });
            public.pop();
        }
        Ok(out)
    }
}
