//! Fixed mixtures on visible decisions. All paths start at the original
//! betting root. Turn and river order is significant.

use super::{Betting, Card, Prepared, Row};
use crate::pot_limit::{Action, Kind};

/// One exact four-card hand at one public decision. The line lists
/// (acting seat, action) pairs, including forced checks. The board
/// supplies the known cards up through this decision. Every omitted
/// action has probability zero. Listed probabilities must sum to one.
#[derive(Clone, Debug, PartialEq)]
pub struct Lock {
    pub line: Vec<(usize, Action)>,
    pub board: Vec<Card>,
    pub hand: [Card; 4],
    pub strategy: Vec<(Action, f64)>,
}

pub(super) struct Bound {
    node: usize,
    board: Vec<Card>,
    hand: [Card; 4],
    policy: Vec<f64>,
}

impl Bound {
    fn key(&self) -> (usize, &[Card], [Card; 4]) {
        (self.node, &self.board, self.hand)
    }
}

impl Betting {
    /// Append locks to the betting input. Duplicate decisions and hands,
    /// invalid cards and unavailable actions are errors. [Prepared::new]
    /// also verifies that every holding is possible in the deal plan.
    /// The compiled locks belong to the caller-supplied betting input.
    pub fn with_locks(
        mut self,
        locks: impl IntoIterator<Item = Lock>,
    ) -> Result<Self, &'static str> {
        for Lock {
            line,
            mut board,
            mut hand,
            strategy,
        } in locks
        {
            let node = self.tree.replay(&line)?;
            if !matches!(node.kind(), Kind::Decision(_)) || node.choices().len() < 2 {
                return Err("Lock a decision with at least two actions.");
            }
            if board.len() != node.board_len() {
                return Err("Provide exactly the board visible at the locked decision.");
            }
            let mut seen = 0u64;
            for &card in board.iter().chain(&hand) {
                if card >= 52 || seen & (1 << card) != 0 {
                    return Err("Check the cards in the locked hand and board.");
                }
                seen |= 1 << card;
            }
            board[..3].sort_unstable();
            hand.sort_unstable();
            let mut policy = vec![0.; node.choices().len()];
            for (i, &(action, weight)) in strategy.iter().enumerate() {
                let slot = node
                    .choices()
                    .position(|(a, _)| a == action)
                    .ok_or("That action is unavailable at the locked decision.")?;
                if strategy[..i].iter().any(|&(a, _)| a == action) {
                    return Err("Specify each locked action once.");
                }
                if !(0.0..=1.0).contains(&weight) {
                    return Err("Use probabilities from zero to one.");
                }
                policy[slot] = weight;
            }
            let total: f64 = policy.iter().sum();
            if (total - 1.).abs() > 1e-12 {
                return Err("The locked probabilities must sum to one.");
            }
            for p in &mut policy {
                *p /= total;
            }
            self.locks.push(Bound {
                node: node.index(),
                board,
                hand,
                policy,
            });
        }
        self.locks.sort_unstable_by(|a, b| a.key().cmp(&b.key()));
        if self
            .locks
            .windows(2)
            .any(|pair| pair[0].key() == pair[1].key())
        {
            return Err("Lock the same hand only once per decision and board.");
        }
        Ok(self)
    }
}

impl<'a> Prepared<'a> {
    pub(super) fn locked(&self) -> impl Iterator<Item = (Row<'a>, &[f64])> {
        self.betting.locks.iter().map(|b| {
            let row = b.row(self).expect("locks checked at preparation");
            (row, b.policy.as_slice())
        })
    }
}
impl Bound {
    pub(super) fn row<'a>(&self, game: &Prepared<'a>) -> Option<Row<'a>> {
        game.lookup(self.node, self.hand, &self.board)
    }
}
