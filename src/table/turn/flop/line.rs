//! Navigate a prepared game one visible card or choice at a time.
//! The betting tree is shared across all public card sequences.
use super::{Card, Game};
use crate::table::streets::Node;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Choice,
    Turn,
    River,
    Finished,
}

/// A cheap, persistent history entry. A viewing hand does not affect
/// which public histories the other player can visit.
#[derive(Clone)]
pub struct Line {
    game: Arc<Game>,
    node: usize,
    board: [Card; 5],
    known: usize,
}
impl Game {
    pub fn line(self: &Arc<Self>) -> Line {
        let [a, b, c] = self.board();
        Line {
            game: self.clone(),
            node: self.tree().root().index(),
            board: [a, b, c, 0, 0],
            known: 3,
        }
    }
}
impl Line {
    pub fn node(&self) -> Node<'_> {
        self.game.tree().node(self.node).unwrap()
    }
    pub fn board(&self) -> &[Card] {
        &self.board[..self.known]
    }
    pub fn later(&self) -> &[Card] {
        &self.board[3..self.known]
    }
    pub fn stage(&self) -> Stage {
        let at = self.node();
        if at.actor().is_none() {
            Stage::Finished
        } else if at.board_len() <= self.known {
            Stage::Choice
        } else if self.known == 3 {
            Stage::Turn
        } else {
            Stage::River
        }
    }
    /// Zero-based action index in the reading. No future card is revealed.
    pub fn choose(&self, index: usize) -> Result<Self, &'static str> {
        if self.stage() != Stage::Choice {
            return Err("There is no betting decision here.");
        }
        let (_, next) = self
            .node()
            .choices()
            .nth(index)
            .ok_or("Choose a move in this decision.")?;
        Ok(Self {
            node: next.index(),
            ..self.clone()
        })
    }
    /// Public support before conditioning on actions. A specific strategy
    /// may give some of these paths zero reach.
    pub fn candidates(&self) -> Vec<Card> {
        match self.stage() {
            Stage::Turn => self.game.cards().map(|(c, _)| c).collect(),
            Stage::River => self
                .game
                .turns
                .get(self.board[3])
                .unwrap()
                .plan
                .runouts()
                .cards()
                .collect(),
            _ => Vec::new(),
        }
    }
    pub fn deal(&self, card: Card) -> Result<Self, &'static str> {
        if !self.candidates().contains(&card) {
            return Err("Choose an available card for the next street.");
        }
        let mut next = self.clone();
        next.board[next.known] = card;
        next.known += 1;
        Ok(next)
    }
    /// Whole-hand net in ticks, in live betting order. The two public
    /// strengths specify an outcome to inspect, not hidden private cards.
    pub fn hand_net(&self, strengths: [u32; 2]) -> Result<[i64; 2], &'static str> {
        let result = self.node().settle(&strengths)?;
        let paid = self.game.chips().paid;
        Ok(std::array::from_fn(|i| result.net[i] - i64::from(paid[i])))
    }
}
