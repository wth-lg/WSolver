//! Replayable three-street inputs. The example hand is a viewer selection.
//! Earlier board actions and the chosen turn and river never enter the solve.
use super::{AtomicBool, Card, Linked, Ordering, Precision, cost::tree};
use crate::{
    postflop::update::METHODS,
    table::{
        external::board::BoardStudy,
        streets::{Level, Sizes},
        turn::{Options, linked::live_pair},
    },
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlopStudy {
    pub source: BoardStudy,
    pub turn: Vec<Level>,
    pub river: Vec<Level>,
    /// Empty means the full deck. A nonempty set conditions all ranges.
    pub turns: Vec<Card>,
    pub method: String,
    pub rounds: u32,
    pub workers: usize,
    pub memory_mib: usize,
    pub compact: bool,
    /// With compact history, additionally round live later-street play.
    /// Older studies keep their original arithmetic.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub small_play: bool,
    /// None chooses the layout from the number of turns and allowance.
    /// This affects storage only, never the folded players' ranges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_weights: Option<bool>,
    /// Target as basis points of the flop pot.
    pub goal_bp: Option<u16>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    flop_study: u32,
    setup: T,
}

impl FlopStudy {
    pub const MAX_BYTES: usize = 64 * 1024;

    pub fn precision(&self) -> Precision {
        if self.small_play {
            Precision::Small
        } else {
            Precision::history(self.compact)
        }
    }

    pub fn set_precision(&mut self, mode: Precision) {
        self.compact = mode != Precision::Double;
        self.small_play = mode == Precision::Small;
    }

    pub fn options(&self, pot: u32) -> Result<Options, &'static str> {
        if self.small_play && !self.compact {
            return Err("Small play requires compact history.");
        }
        if !(1..=512).contains(&self.rounds)
            || !(1..=16).contains(&self.workers)
            || !(1..=32768).contains(&self.memory_mib)
        {
            return Err("Choose 1–512 rounds, 1–16 workers and up to 32,768 MiB.");
        }
        if self.goal_bp.is_some_and(|bp| !(1..=10000).contains(&bp)) {
            return Err("Choose a positive gap up to 100% of the flop pot.");
        }
        let method = METHODS
            .iter()
            .find(|m| m.2 == self.method)
            .ok_or("Unknown flop method.")?
            .0;
        Ok(Options {
            method,
            rounds: self.rounds,
            check_every: if self.goal_bp.is_some() { 8 } else { 0 },
            target: self
                .goal_bp
                .map(|bp| f64::from(pot) * f64::from(bp) / 10000.),
            bytes: self.memory_mib << 20,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        self.opening().map(|_| ())
    }

    /// Replay the public line and return the first two seats in action order,
    /// payments and remaining stacks. This does not fit any private ranges.
    pub fn opening(&self) -> Result<([usize; 2], crate::table::turn::Chips), String> {
        self.options(1)?;
        let s = &self.source;
        if s.board.len() != 3 || s.rounds.len() != 1 || !s.rounds[0].moves.is_empty() {
            return Err("Save three board cards before any flop actions.".into());
        }
        let g = &s.preflop.game;
        if g.stacks.len() > 6 {
            return Err("Start with at most six seats.".into());
        }
        let (t, id) = s.replay_public()?;
        let (seats, chips) = live_pair(g, t.node(id).unwrap())?;
        if self.turns.len() > 49
            || self
                .turns
                .iter()
                .enumerate()
                .any(|(i, c)| *c >= 52 || s.board.contains(c) || self.turns[..i].contains(c))
        {
            return Err("Select distinct turn cards outside the flop.".into());
        }
        let menus = Sizes {
            flop: s.rounds[0].levels.clone(),
            turn: self.turn.clone(),
            river: self.river.clone(),
        }
        .for_pair(g.stacks.len(), seats)?;
        tree(chips, &menus)?;
        Ok((seats, chips))
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let body = serde_json::to_string(&Document {
            flop_study: 1,
            setup: self,
        })
        .map_err(|e| e.to_string())?;
        Self::size(body.len())?;
        Ok(body)
    }

    pub fn from_json(data: &[u8]) -> Result<Self, String> {
        Self::size(data.len())?;
        let doc: Document<Self> =
            crate::from_json(data).map_err(|_| "Check the flop setup and its fields.")?;
        if doc.flop_study != 1 {
            return Err("Unsupported flop study version.".into());
        }
        doc.setup.validate()?;
        Ok(doc.setup)
    }

    fn size(n: usize) -> Result<(), String> {
        if n > Self::MAX_BYTES {
            return Err("Use a flop setup no larger than 64 KiB.".into());
        }
        Ok(())
    }

    /// Train preflop only. The original one-street training settings
    /// in the board template are never used to learn a flop strategy.
    pub fn rebuild(&self, stop: &AtomicBool) -> Result<Option<Linked>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.validate()?;
        let s = &self.source;
        let pre = &s.preflop;
        let Some(fit) = pre.schedule.solve(&pre.game, &pre.line, stop, |_, _| {})? else {
            return Ok(None);
        };
        self.from_profile(&fit.reply).map(Some)
    }

    pub fn from_profile(
        &self,
        profile: &crate::table::external::Profile,
    ) -> Result<Linked, String> {
        self.validate()?;
        let s = &self.source;
        let line = s.start_line(profile)?;
        let flop = line.flop(
            s.board.as_slice().try_into().unwrap(),
            s.rounds[0].levels.clone(),
            BoardStudy::MAX_NODES,
        )?;
        Ok(flop.joint_flop()?)
    }
}
