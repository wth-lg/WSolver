//! A one-street study conditional on a line in a frozen six-seat profile.
//! Earlier players trained for a checkdown. Later play cannot change that
//! model. Folded hands and all their earlier decisions still affect the deal.

mod advance;
mod assessment;
mod bookmark;
mod chance;
mod checks;
mod fit;
mod plan;
mod play;
mod prices;
mod reply;
pub use advance::StreetTraining;
pub use assessment::{Assessment, Comparison, Grade, PriceSource};
pub use bookmark::{Bookmark, DrillSpot, Exercise, Question, Recovered};
pub use chance::{Chance, Deal};
pub use checks::Budgets;
pub use fit::{Decision, Estimate, Study};
pub use plan::Plan;
pub use play::Practice;
pub use prices::Prices;
pub use reply::{Replies, Seat, Test};

use super::{Action, CLASSES, COMBOS, Game, Profile, SEATS};
use crate::table::{heads_up::class_index, streets::Street};
use chop_solver::{cards::Card, equity::combo_cards};
use std::sync::Arc;

/// One seat's contribution to the likelihood of the observed line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prior {
    /// Product of this player's action probabilities with these cards.
    /// Before normalization, opponent ranges or hidden card collisions.
    pub likelihood: f64,
    /// At least one preceding choice used the uniform fallback for a missing policy.
    pub fallback: bool,
    /// This physical pair was observed at each choice made by the seat.
    /// Preflop uses the shared class policy. Later actions use physical pairs.
    pub observed: bool,
}

#[derive(Clone, Copy)]
struct Weight {
    mass: f64,
    fallback: bool,
    seen: u16,
}

/// Public information and six frozen ranges. The ranges are small enough to
/// keep independently of the whole preflop strategy. Amounts are ticks.
#[derive(Clone)]
pub struct Flop {
    preflop: super::Options,
    opening_rule: super::Rule,
    game: Game,
    line: Vec<(usize, Action)>,
    board: Vec<Card>,
    previous: Option<Arc<advance::History>>,
    live: u16,
    committed: [u32; SEATS],
    weights: [[Weight; CLASSES]; SEATS],
    bits: [u16; COMBOS],
}

impl Profile {
    /// Freeze a completed betting round with at least two equal live stacks.
    /// Include every observed action in order, even the final call or check.
    pub fn flop(
        &self,
        line: &[(usize, Action)],
        mut board: [Card; 3],
    ) -> Result<Flop, &'static str> {
        board.sort_unstable();
        if board[2] >= 52 || board[0] == board[1] || board[1] == board[2] {
            return Err("Choose three different flop cards.");
        }
        let game = &self.opening.game;
        let mut node = self.tree().root();
        let mut weights = [[Weight {
            mass: 1.,
            fallback: false,
            seen: u16::MAX,
        }; CLASSES]; SEATS];
        for &(seat, action) in line {
            let child = node.play(seat, action)?;
            let d = self
                .decision(node.index())
                .ok_or("The preflop line already ended.")?;
            let index = d
                .actions
                .iter()
                .position(|&a| a == action)
                .ok_or("Missing preflop strategy.")?;
            for (w, c) in weights[seat].iter_mut().zip(&d.classes) {
                w.mass *= c.strategy()[index];
                w.fallback |= c.seen == 0;
                w.seen &= c.seen;
            }
            node = child;
        }
        if node.actor().is_some() {
            return Err("Finish preflop betting first.");
        }
        let live = node.live_mask();
        if live.count_ones() < 2 {
            return Err("The last player won before the flop.");
        }
        let committed = std::array::from_fn(|i| game.ante + node.bets()[i]);
        let mut left = (0..SEATS)
            .filter(|&i| live & (1 << i) != 0)
            .map(|i| game.stacks[i] - committed[i]);
        let stack = left.next().unwrap();
        if stack == 0 || left.any(|s| s != stack) {
            return Err("Flop betting needs equal stacks with chips left behind.");
        }
        if weights.iter().any(|row| row.iter().all(|w| w.mass == 0.)) {
            return Err("A seat never plays this line. Try another preflop choice.");
        }
        Ok(Flop {
            preflop: self.options(),
            opening_rule: self.rule(),
            game: game.clone(),
            line: line.to_vec(),
            board: board.into(),
            previous: None,
            live,
            committed,
            weights,
            bits: self.bits,
        })
    }
}

impl Flop {
    /// The frozen opening profile used for every subsequent street.
    pub fn opening_training(&self) -> (super::Rule, super::Options) {
        (self.opening_rule, self.preflop)
    }
    pub fn game(&self) -> &Game {
        &self.game
    }
    /// All public actions up to the beginning of this street.
    pub fn line(&self) -> &[(usize, Action)] {
        &self.line
    }
    /// The completed rounds, starting with preflop and excluding this street.
    /// Each slice borrows from [Self::line]. Bet totals restart on each street.
    pub fn completed_rounds(&self) -> impl ExactSizeIterator<Item = &[(usize, Action)]> {
        let n = self.board.len() - 2;
        let mut cuts = [0, self.line.len(), self.line.len(), self.line.len()];
        if let Some(h) = &self.previous {
            cuts[1..n].copy_from_slice(&h.starts[..n - 1]);
        }
        (0..n).map(move |i| &self.line[cuts[i]..cuts[i + 1]])
    }

    /// The original three flop cards.
    pub fn board(&self) -> [Card; 3] {
        self.board[..3].try_into().unwrap()
    }
    /// The sorted flop followed by any turn and river cards in deal order.
    pub fn community(&self) -> &[Card] {
        &self.board
    }
    pub fn street(&self) -> Street {
        match self.board.len() {
            3 => Street::Flop,
            4 => Street::Turn,
            _ => Street::River,
        }
    }
    pub fn live_mask(&self) -> u16 {
        self.live
    }
    pub fn committed(&self) -> &[u32; SEATS] {
        &self.committed
    }
    pub fn remaining(&self) -> [u32; SEATS] {
        std::array::from_fn(|i| self.game.stacks[i] - self.committed[i])
    }
    pub fn pot(&self) -> u64 {
        self.committed.iter().copied().map(u64::from).sum()
    }
    pub fn first(&self) -> usize {
        (1..=SEATS)
            .map(|i| (self.game.button + i) % SEATS)
            .find(|&s| self.live & (1 << s) != 0)
            .unwrap()
    }

    /// Include folded seats. A pair containing a board card is unavailable.
    /// A legal pair that never takes this path has likelihood zero.
    pub fn prior(&self, seat: usize, combo: u16) -> Option<Prior> {
        let id = combo as usize;
        let w = self.weights.get(seat)?[class_index(id)?];
        if combo_cards(id).iter().any(|c| self.board.contains(c)) {
            return None;
        }
        if let Some(h) = &self.previous {
            return Some(h.hands[seat][id]);
        }
        Some(Prior {
            likelihood: w.mass,
            fallback: w.fallback,
            observed: w.seen & self.bits[id] != 0,
        })
    }
}
