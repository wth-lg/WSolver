//! Allocation-free seven-card comparison for the sampling loop.
//! A rank mask compares lexicographically when both masks have the same size.

use crate::equity::features::Category;
use chop_solver::cards::{Card, rank, suit};

fn top(mut ranks: u16, n: u32) -> u16 {
    while ranks.count_ones() > n {
        ranks &= ranks - 1;
    }
    ranks
}

fn straight(ranks: u16) -> u16 {
    let r = ranks << 1 | ranks >> 12; // Ace also plays below the deuce.
    let adjacent = r & (r << 1);
    top(adjacent & (adjacent << 2) & (r << 4), 1)
}

#[derive(Default, Clone, Copy)]
struct Hand {
    suits: [u16; 4],
    ranks: u16,
    pairs: u16,
    trips: u16,
    quads: u16,
}

impl Hand {
    fn add(&mut self, c: Card) {
        let bit = 1 << rank(c);
        self.suits[suit(c) as usize] |= bit;
        self.quads |= self.trips & bit;
        self.trips |= self.pairs & bit;
        self.pairs |= self.ranks & bit;
        self.ranks |= bit;
    }

    fn strength(self) -> (Category, u16, u16) {
        use Category::*;
        // Five distinct suited ranks leave too few cards for a full house or quads.
        if let Some(flush) = self.suits.into_iter().find(|s| s.count_ones() >= 5) {
            let high = straight(flush);
            return if high != 0 {
                (StraightFlush, high, 0)
            } else {
                (Flush, top(flush, 5), 0)
            };
        }
        if self.quads != 0 {
            return (FourOfAKind, self.quads, top(self.ranks ^ self.quads, 1));
        }
        let three = top(self.trips, 1);
        if three != 0 && self.pairs != three {
            return (FullHouse, three, top(self.pairs ^ three, 1));
        }
        let high = straight(self.ranks);
        if high != 0 {
            return (Straight, high, 0);
        }
        if three != 0 {
            return (ThreeOfAKind, three, top(self.ranks ^ three, 2));
        }
        let pairs = top(self.pairs, 2);
        match pairs.count_ones() {
            0 => (HighCard, top(self.ranks, 5), 0),
            1 => (OnePair, pairs, top(self.ranks ^ pairs, 3)),
            _ => (TwoPair, pairs, top(self.ranks ^ pairs, 1)),
        }
    }
}

pub(super) fn winners(board: [Card; 5], hands: &[[Card; 2]]) -> u16 {
    let mut common = Hand::default();
    for c in board {
        common.add(c);
    }
    let mut best = (Category::HighCard, 0, 0);
    let mut winners = 0;
    for (seat, &[a, b]) in hands.iter().enumerate() {
        let mut hand = common;
        hand.add(a);
        hand.add(b);
        let score = hand.strength();
        if score > best {
            best = score;
            winners = 0;
        }
        if score == best {
            winners |= 1 << seat;
        }
    }
    winners
}
