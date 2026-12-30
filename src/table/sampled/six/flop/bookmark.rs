//! Versioned public input for a decision. Worker counts and memory limits
//! belong to the machine replaying it. No policy or private deal goes on disk.
mod preview;
mod questions;
pub use questions::{Exercise, Question, Recovered};
mod restore;
use super::{
    super::{EXAMPLE, Options, Rule, Sampling, TWO_SIZES, ThreeBet},
    Action, Card, Game, SEATS, Study,
};
use crate::table::Menu;
pub use preview::DrillSpot;
use serde::{Deserialize, Serialize};

type Line = Vec<(usize, Action)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Format {
    SixSeatV1,
}

/// The public game and actions ending at an open decision. Amounts use half
/// blinds. The button is seat 3, blinds 4 and 5, with 100 bb each and no ante.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    format: Format,
    board: Vec<Card>,
    preflop: Round,
    streets: Vec<Street>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Street {
    round: Round,
    sampling: Sampling,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Round {
    bets: Vec<u32>,
    raises: Vec<u32>,
    actions: Line,
    rule: Rule,
    seed: u64,
    start: u64,
    batches: u32,
    batch_size: usize,
}

impl Round {
    fn capture(
        menus: &[Menu],
        line: &[(usize, Action)],
        rule: Rule,
        o: Options,
    ) -> Result<Self, &'static str> {
        if !(1..=2).contains(&menus.len()) || menus.iter().any(|m| m.all_in || m.to.is_empty()) {
            return Err("Save a game with one or two explicit betting levels.");
        }
        Ok(Self {
            bets: menus[0].to.clone(),
            raises: menus.get(1).map_or_else(Vec::new, |m| m.to.clone()),
            actions: line.into(),
            rule,
            seed: o.seed,
            start: o.start,
            batches: o.batches,
            batch_size: o.batch_size,
        })
    }
    fn opening(&self) -> Result<(Game, Options), String> {
        if !self.raises.is_empty() {
            let setup = ThreeBet::new(&self.bets, &self.raises)?;
            return Ok((setup.game(), setup.options()));
        }
        let opts = match self.bets.as_slice() {
            [_] => EXAMPLE,
            [a, b] if a < b => TWO_SIZES,
            _ => return Err("Choose one or two increasing opening sizes.".into()),
        };
        if self.bets.iter().any(|n| !(4..=200).contains(n)) {
            return Err("Open between 2 and 100 bb.".into());
        }
        Ok((
            Game {
                stacks: vec![200; SEATS],
                button: 3,
                small_blind: 1,
                big_blind: 2,
                ante: 0,
                allow_limps: true,
                raises: vec![Menu {
                    to: self.bets.clone(),
                    all_in: false,
                }],
            },
            opts,
        ))
    }

    fn bounded(&self, max: Options) -> Result<(), &'static str> {
        if self.batches == 0
            || self.batches > max.batches
            || self.batch_size == 0
            || self.batch_size > max.batch_size
            || self
                .start
                .checked_add(u64::from(self.batches) * self.batch_size as u64)
                .is_none()
        {
            return Err("Use a training budget within this lesson's limits.");
        }
        Ok(())
    }
}

impl Study {
    /// Keep the visible flop order and the exact menus, even on rounds with
    /// no bets. Pass only the actions on the current street.
    pub fn bookmark(&self, flop: [Card; 3], line: &[(usize, Action)]) -> Result<Bookmark, String> {
        let plan = self.plan();
        let start = plan.start();
        let mut sorted = flop;
        sorted.sort_unstable();
        if sorted != start.board() {
            return Err("These cards do not match the study.".into());
        }
        if plan.tree().replay(line)?.actor().is_none() {
            return Err("Choose a seat with a decision left.".into());
        }
        let g = start.game();
        if g.stacks != [200; SEATS]
            || g.button != 3
            || (g.small_blind, g.big_blind, g.ante) != (1, 2, 0)
            || g.allow_limps != (g.raises.len() == 1)
        {
            return Err("Save a 100 bb lesson with limps or 3-bets.".into());
        }
        let mut rounds = start.completed_rounds();
        let (rule, options) = start.opening_training();
        let preflop = Round::capture(&g.raises, rounds.next().unwrap(), rule, options)?;
        preflop.bounded(preflop.opening()?.1)?;
        let mut board = start.community().to_vec();
        board[..3].copy_from_slice(&flop);
        let m = plan.menus();
        let mut streets = Vec::new();
        for ((training, moves), menu) in self
            .street_training()
            .zip(rounds.chain([line]))
            .zip([&m.flop, &m.turn, &m.river])
        {
            let round = Round::capture(menu, moves, training.rule, training.options)?;
            round.bounded(Options {
                batches: 80,
                ..plan.options()
            })?;
            streets.push(Street {
                round,
                sampling: training.sampling,
            });
        }
        Ok(Bookmark {
            format: Format::SixSeatV1,
            board,
            preflop,
            streets,
        })
    }
}

impl Bookmark {
    /// Board in the user's display order.
    pub fn board(&self) -> &[Card] {
        &self.board
    }
    /// Public actions on the street being practiced.
    pub fn decisions(&self) -> &[(usize, Action)] {
        self.streets
            .last()
            .map_or(&[], |s| s.round.actions.as_slice())
    }
}
