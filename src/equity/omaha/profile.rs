//! Current Omaha hand strength relative to the public board.
//!
//! A pair here means two private cards, regardless of their ranks. Every
//! live pair can be extended to a four-card hand. The maximum across those
//! pairs is therefore the strongest possible Omaha high, even on a flop.
//! This is a deck calculation. No strategy or opponent range is applied.

mod draws;
pub use draws::{Completion, DrawTable, Draws};

use super::{Selection, best_five, five, mask};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_cards},
};

#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub cards: [Card; 2],
    /// Same comparison scale as [Selection::rank].
    pub rank: u32,
}

impl Pair {
    fn blocked(self, hand: u64) -> bool {
        mask(&self.cards) & hand != 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Made {
    pub best: Selection,
    /// Strongest legal opposing pair once all four private cards are removed.
    pub reply: Pair,
    /// Count each pair once even when both cards are held.
    pub blocked: usize,
    pub top_pairs: usize,
    /// Whether the hand reaches the absolute best rank on this board.
    pub nuts: bool,
}

impl Made {
    /// Even an unrestricted opponent cannot win at this instant. Ties count.
    pub fn unbeaten(&self) -> bool {
        self.best.rank >= self.reply.rank
    }
}

/// Build once per public board, then inspect as many hands as needed.
#[derive(Debug)]
pub struct Board {
    cards: Vec<Card>,
    ordered: Vec<Pair>,
    top: usize,
}

impl Board {
    pub fn new(cards: &[Card]) -> Result<Self, &'static str> {
        if !(3..=5).contains(&cards.len()) {
            return Err("expected a flop, turn or river");
        }
        if cards.iter().any(|&card| card >= 52) || mask(cards).count_ones() as usize != cards.len()
        {
            return Err("expected distinct board cards in the deck");
        }
        let dead = mask(cards);
        let mut ordered = Vec::with_capacity(COMBOS);
        for pair in (0..COMBOS).map(combo_cards) {
            if mask(&pair) & dead != 0 {
                continue;
            }
            let [a, b] = pair;
            let mut rank = 0;
            for i in 0..cards.len() - 2 {
                for j in i + 1..cards.len() - 1 {
                    for &z in &cards[j + 1..] {
                        rank = rank.max(five::strength([a, b, cards[i], cards[j], z]));
                    }
                }
            }
            ordered.push(Pair { cards: pair, rank });
        }
        ordered.sort_unstable_by_key(|p| std::cmp::Reverse(p.rank));
        let top = ordered.partition_point(|p| p.rank == ordered[0].rank);
        Ok(Self {
            cards: cards.to_vec(),
            ordered,
            top,
        })
    }

    /// All ways to make the absolute best hand using exactly two private cards.
    pub fn top_pairs(&self) -> &[Pair] {
        &self.ordered[..self.top]
    }

    pub fn inspect(&self, hand: [Card; 4]) -> Result<Made, String> {
        let best = best_five(&self.cards, hand)?;
        let dead = mask(&hand);
        let tops = self.top_pairs();
        let blocked = tops.iter().filter(|p| p.blocked(dead)).count();
        // At most nine cards are out of the deck. A live pair always exists.
        let reply = *self
            .ordered
            .iter()
            .find(|p| !p.blocked(dead))
            .expect("live opponent pair");
        Ok(Made {
            nuts: best.rank == tops[0].rank,
            best,
            reply,
            top_pairs: tops.len(),
            blocked,
        })
    }
}
