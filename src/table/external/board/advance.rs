//! Train each new street separately. Freeze the last action, retain
//! all earlier blockers and reveal only one new public card.

use super::{Action, Board, Card, Fit, Level, Line, Street, Tree};
use chop_solver::equity::combo_cards;
use std::ops::Range;

impl Line {
    /// Fixed actions on one earlier betting round.
    pub fn earlier(&self, street: Street) -> Option<&[(usize, Action)]> {
        let end = self.preflop.steps().len();
        match street {
            Street::Preflop => Some(&self.actions[..end]),
            Street::Flop => Some(&self.actions[end..*self.rounds.first()?]),
            Street::Turn => Some(&self.actions[*self.rounds.first()?..*self.rounds.get(1)?]),
            Street::River => None,
        }
    }
}

impl Board {
    /// Nonoverlapping proposal intervals per street. Preflop fitting
    /// and evaluation share the first 2^31. Use a different offset to
    /// repeat pricing independently on the same street. Sibling boards
    /// deliberately share random numbers for paired comparisons.
    pub fn proposals(&self) -> Range<u64> {
        let i = self.cards.len() as u64 - 2;
        (i << 31)..((i + 1) << 31)
    }
}

impl Fit {
    /// Move one finished betting line forward. The new game knows the
    /// actual betting on earlier rounds. It never changes the policies
    /// or prices of a preceding fit. All remaining cards are hidden.
    pub fn advance(
        &self,
        index: usize,
        card: Card,
        levels: Vec<Level>,
        limit: usize,
    ) -> Result<Board, &'static str> {
        let p = self.policy();
        let b = p.board();
        let mut sizes = b.sizes.clone();
        let target = match b.cards.len() {
            3 => {
                sizes.turn = levels;
                Street::Turn
            }
            4 => {
                sizes.river = levels;
                Street::River
            }
            _ => return Err("There are no cards after the river."),
        };
        if card >= 52 || b.cards.contains(&card) {
            return Err("Choose a new card outside the current board.");
        }
        let node = b
            .tree
            .node(index)
            .ok_or("Choose a position in the current tree.")?;
        if node.actor().is_some() {
            return Err("Finish betting before dealing the next card.");
        }
        let mut cards = b.cards.clone();
        cards.push(card);
        let mut line = b.line.clone();
        line.weights = p.reach(index)?;
        for row in &mut line.weights {
            for (h, w) in row.iter_mut().enumerate() {
                if combo_cards(h).contains(&card) {
                    *w = 0.;
                }
            }
            if !row.iter().any(|&x| x > 0.) {
                return Err("This card and action leave a player without any hands.");
            }
        }
        line.actions.extend(p.actions(index)?);
        line.rounds.push(line.actions.len());
        line.next = self.plan().end();
        let tree = Tree::at_street_with_sizes(&line.game, &sizes, &line.actions, target, limit)?;
        Ok(Board {
            line,
            sizes,
            tree,
            cards,
        })
    }
}
