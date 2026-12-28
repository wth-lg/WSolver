use super::{Chart, Combo};
use crate::equity::omaha::{Selection, best_five, mask};

/// From the caller's perspective. Shared cards rule out a deal entirely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResultForCaller {
    Win,
    Tie,
    Loss,
    Blocked,
}

#[derive(Clone, Copy, Debug)]
pub struct Opponent {
    /// Original betting frequency, before removing the caller's cards.
    pub hand: Combo,
    pub result: ResultForCaller,
}

#[derive(Debug)]
pub struct Detail {
    pub best: Selection,
    /// One entry per betting hand clear of the board, grouped by outcome.
    pub opponents: Vec<Opponent>,
    /// Number of entries sharing at least one card with the caller.
    pub blocked: usize,
}

impl Chart {
    /// Explain just one row, even if the caller blocks every opponent.
    /// Reuse each opponent's rank from the original comparison.
    pub fn detail(&self, index: usize) -> Option<Detail> {
        use ResultForCaller::*;
        let cards = self.rows.get(index)?.hand.cards;
        let best = best_five(&self.board, cards).ok()?;
        let held = mask(&cards);
        let mut blocked = 0;
        let mut opponents: Vec<_> = self
            .bets
            .iter()
            .map(|b| {
                let result = if held & b.held != 0 {
                    blocked += 1;
                    Blocked
                } else {
                    match best.rank.cmp(&b.rank) {
                        std::cmp::Ordering::Greater => Win,
                        std::cmp::Ordering::Equal => Tie,
                        std::cmp::Ordering::Less => Loss,
                    }
                };
                Opponent {
                    hand: b.hand,
                    result,
                }
            })
            .collect();
        opponents.sort_by_key(|b| b.result);
        Some(Detail {
            best,
            opponents,
            blocked,
        })
    }
}
