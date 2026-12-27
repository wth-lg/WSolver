//! Seven-card high without allocating pair or trip lists in the board loop.

use chop_solver::cards::{Card, rank, suit};

#[derive(Clone, Copy, Default)]
pub(super) struct Cards([u16; 4]);

fn top(mut ranks: u16, count: u32) -> u16 {
    while ranks.count_ones() > count {
        ranks &= ranks - 1;
    }
    ranks
}

fn straight(ranks: u16) -> u16 {
    let ends = ranks & (ranks << 1) & (ranks << 2) & (ranks << 3) & (ranks << 4);
    let wheel = ranks & 0x100f == 0x100f;
    top(ends | (u16::from(wheel) << 3), 1)
}

impl Cards {
    pub(super) fn add(mut self, card: Card) -> Self {
        self.0[suit(card) as usize] |= 1 << rank(card);
        self
    }

    // Compare category, then primary ranks, then kickers. The highest
    // differing bit orders equal-sized sets of ranks lexicographically.
    pub(super) fn strength(self) -> (u8, u16, u16) {
        // Five distinct ranks leave too few duplicates for quads or a full house.
        if let Some(flush) = self.0.into_iter().find(|m| m.count_ones() >= 5) {
            return match straight(flush) {
                0 => (5, top(flush, 5), 0),
                high => (8, high, 0),
            };
        }
        let [a, b, c, d] = self.0;
        let all = a | b | c | d;
        let high = straight(all);
        if high != 0 {
            return (4, high, 0);
        }
        let quads = a & b & c & d;
        if quads != 0 {
            return (7, quads, top(all ^ quads, 1));
        }
        let pairs = (a & b) | (c & d) | ((a | b) & (c | d));
        let trips = (a & b & (c | d)) | (c & d & (a | b));
        if trips != 0 {
            let three = top(trips, 1);
            let other = pairs ^ three;
            return if other != 0 {
                (6, three, top(other, 1))
            } else {
                (3, three, top(all ^ three, 2))
            };
        }
        match pairs.count_ones() {
            0 => (0, top(all, 5), 0),
            1 => (1, pairs, top(all ^ pairs, 3)),
            _ => {
                let two = top(pairs, 2);
                (2, two, top(all ^ two, 1))
            }
        }
    }
}
