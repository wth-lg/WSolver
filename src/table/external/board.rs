//! One new street after a preflop fit. Earlier actions and ranges
//! remain fixed, including the hands of players who folded.
//! The old fit assumed no further bets. These continuation values do
//! not change that fit or guarantee safe subgame replacement.

mod advance;
mod flops;
mod mixed;
pub mod presets;
pub use flops::Flops;
pub use mixed::{FlopDrill, Mixed};
mod rebuild;
mod setup;
pub use rebuild::Rebuilt;
pub use setup::{BoardStudy, RoundSetup};
mod response;
pub use response::{Checkup, Deviation, Duel};
mod practice;
mod report;
pub use practice::{Assessment, Exercise, Question};
pub use report::{Analysis, Figure, Reading};
mod quote;
pub use quote::{Prices, Quote};
mod train;
pub use train::{Algorithm, Fit, Progress, train, train_at};
mod plan;
pub use plan::{Config, Plan, Task};
mod walk;
pub use walk::Change;
mod policy;
pub use policy::Policy;
mod pay;
pub use pay::Value;
mod ranks;
pub use ranks::{Opponents, Ranks};
mod deck;
use super::{Action, Game, Profile, Reach};
use crate::table::{
    heads_up::class_index,
    streets::{Level, Sizes, Street, Tree},
};
use chop_solver::{cards::Card, equity::COMBOS};
pub use deck::{Deck, Draw};

/// All earlier betting. The public line and the likelihoods for each
/// seat remain inseparable, even when newly revealed cards block hands.
#[derive(Clone, Debug)]
pub struct Line {
    game: Game,
    preflop: Reach,
    actions: Vec<(usize, Action)>,
    rounds: Vec<usize>,
    weights: Vec<Vec<f64>>,
    seed: u64,
    next: u64,
}

impl Profile {
    /// Append the final choices relative to the beginning of this fit.
    /// At least two players must have chips and be able to act on the flop.
    pub fn to_flop(&self, line: &[Action]) -> Result<Line, &'static str> {
        let mut pos = self.start();
        for &action in line {
            let seat = pos.actor().ok_or("Preflop betting already ended.")?;
            pos = pos.play(seat, action)?;
        }
        if pos.actor().is_some() {
            return Err("Finish the preflop action first.");
        }
        let game = self.game();
        if pos
            .bets()
            .iter()
            .enumerate()
            .filter(|&(s, &paid)| {
                pos.live_mask() & (1 << s) != 0 && paid + game.ante < game.stacks[s]
            })
            .count()
            < 2
        {
            return Err("No more betting is possible in this hand.");
        }
        let preflop = self.finish(line)?;
        let actions = preflop.steps().iter().map(|s| (s.seat, s.action)).collect();
        let weights = (0..game.stacks.len())
            .map(|seat| {
                let w = preflop.weights(seat).unwrap();
                (0..COMBOS).map(|id| w[class_index(id).unwrap()]).collect()
            })
            .collect();
        Ok(Line {
            game: game.clone(),
            preflop,
            actions,
            rounds: Vec::new(),
            weights,
            seed: self.options().seed,
            next: self.next(),
        })
    }
}

impl Line {
    pub fn game(&self) -> &Game {
        &self.game
    }
    pub fn preflop(&self) -> &Reach {
        &self.preflop
    }
    pub fn actions(&self) -> &[(usize, Action)] {
        &self.actions
    }
    /// One entry per physical pair, before removing blockers. A weight
    /// is the chance of this player's prior actions given that pair.
    pub fn weights(&self, seat: usize) -> Option<&[f64]> {
        self.weights.get(seat).map(Vec::as_slice)
    }
    /// Original seed and first proposal after the preceding training.
    pub fn stream(&self) -> (u64, u64) {
        (self.seed, self.next)
    }

    /// Show three public cards and choose the bets at this round.
    /// Every hand must also be compatible with all other seats at deal time.
    pub fn flop(
        &self,
        cards: [Card; 3],
        levels: Vec<Level>,
        limit: usize,
    ) -> Result<Board, &'static str> {
        if !self.rounds.is_empty() {
            return Err("Use the original preflop line to start a new flop.");
        }
        if cards
            .iter()
            .enumerate()
            .any(|(i, &c)| c >= 52 || cards[..i].contains(&c))
        {
            return Err("Use three distinct cards from the deck.");
        }
        let sizes = Sizes {
            flop: levels,
            ..Sizes::default()
        };
        let tree =
            Tree::at_street_with_sizes(&self.game, &sizes, &self.actions, Street::Flop, limit)?;
        Ok(Board {
            line: self.clone(),
            sizes,
            tree,
            cards: cards.to_vec(),
        })
    }
}

/// The available actions depend only on the public game. Earlier
/// folded hands still matter when evaluating the current board.
#[derive(Debug)]
pub struct Board {
    line: Line,
    sizes: Sizes,
    tree: Tree,
    cards: Vec<Card>,
}

impl Board {
    pub fn line(&self) -> &Line {
        &self.line
    }
    pub fn sizes(&self) -> &Sizes {
        &self.sizes
    }
    pub fn tree(&self) -> &Tree {
        &self.tree
    }
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }
}
