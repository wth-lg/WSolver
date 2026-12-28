//! On one river the best score for each hole pair is independent of the
//! two unplayed cards. Share the 1,081 live pairs across both players.

use super::{Combo, five, mask, select, sweep::Ranked};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_cards, combo_index},
};
use rayon::prelude::*;

pub(super) struct RiverRanks([u32; COMBOS]);

impl RiverRanks {
    /// Build in the caller's pool on a validated, complete board.
    pub(super) fn new(board: &[Card; 5]) -> Self {
        let dead = mask(board);
        let mut ranks = [0; COMBOS];
        ranks
            .par_iter_mut()
            .with_min_len(64)
            .enumerate()
            .for_each(|(i, score)| {
                let [p, q] = combo_cards(i);
                if dead & ((1 << p) | (1 << q)) != 0 {
                    return;
                }
                for x in 0..3 {
                    for y in x + 1..4 {
                        for &z in &board[y + 1..] {
                            *score = (*score).max(five::strength([p, q, board[x], board[y], z]));
                        }
                    }
                }
            });
        Self(ranks)
    }

    /// The caller has already removed hands that overlap the board.
    #[inline]
    pub(super) fn score(&self, [a, b, c, d]: [Card; 4]) -> u32 {
        let pair = |p, q| self.0[combo_index(p, q)];
        pair(a, b)
            .max(pair(a, c))
            .max(pair(a, d))
            .max(pair(b, c))
            .max(pair(b, d))
            .max(pair(c, d))
    }
}

/// Rank board-compatible holdings without changing their order. Small
/// ranges use the direct evaluator to avoid building the pair table.
pub(super) fn both(board: &[Card; 5], [left, right]: [&[Combo]; 2]) -> [Vec<Ranked>; 2] {
    let table = (left.len() + right.len() >= 384).then(|| RiverRanks::new(board));
    [left, right].map(|hands| {
        hands
            .par_iter()
            .map(|&hand| Ranked {
                held: mask(&hand.cards),
                rank: match &table {
                    Some(t) => t.score(hand.cards),
                    None => select(board, hand.cards).0,
                },
                hand,
            })
            .collect()
    })
}
