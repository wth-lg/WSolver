//! Portable turn inputs. Rebuild earlier strategies locally. The second
//! BoardStudy budget is retained for a single-street replay only.
use super::{AtomicBool, Options};
use crate::postflop::update::METHODS;
use crate::table::{
    external::board::{Board, BoardStudy},
    streets::{Level, Sizes},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub enum RiverBets {
    MatchTurn,
    Checkdown { cached: bool },
    Separate(Vec<Level>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnStudy {
    pub source: BoardStudy,
    pub river: RiverBets,
    pub method: String,
    pub rounds: u32,
    pub workers: usize,
    pub memory_mib: usize,
    /// 1 basis point = 0.01% of the turn pot.
    pub goal_bp: Option<u16>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    turn_study: u32,
    setup: T,
}

impl TurnStudy {
    pub const MAX_BYTES: usize = 64 * 1024;

    pub fn river_levels(&self) -> Result<Vec<Level>, &'static str> {
        match &self.river {
            RiverBets::MatchTurn => Ok(self
                .source
                .rounds
                .get(1)
                .ok_or("Choose a turn first.")?
                .levels
                .clone()),
            RiverBets::Separate(levels) if levels.is_empty() => {
                Err("Use checkdown for a river without bets.")
            }
            RiverBets::Separate(levels) => Ok(levels.clone()),
            RiverBets::Checkdown { .. } => Ok(vec![]),
        }
    }

    pub fn options(&self, pot: u32) -> Result<Options, &'static str> {
        if !(1..=512).contains(&self.rounds)
            || !(1..=16).contains(&self.workers)
            || !(1..=crate::MAX_SOLVE_MIB).contains(&self.memory_mib)
        {
            return Err("Choose 1–512 rounds, 1–16 workers and a supported training memory limit.");
        }
        if self.goal_bp.is_some_and(|v| !(1..=10000).contains(&v)) {
            return Err("Choose a positive gap of at most 100%.");
        }
        let method = METHODS
            .iter()
            .find(|m| m.2 == self.method)
            .ok_or("Unknown turn method.")?
            .0;
        Ok(Options {
            method,
            rounds: self.rounds,
            check_every: if self.goal_bp.is_some() { 8 } else { 0 },
            target: self
                .goal_bp
                .map(|bp| f64::from(bp) * f64::from(pot) / 10000.),
            bytes: self.memory_mib << 20,
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        self.options(1)?;
        let s = &self.source;
        if s.board.len() != 4 || s.rounds.len() != 2 || !s.rounds[1].moves.is_empty() {
            return Err("Save four board cards before any turn bets.".into());
        }
        let (tree, index) = s.replay_public()?;
        let root = tree.node(index).unwrap();
        let players = s.preflop.game.stacks.len();
        if players > 6 || root.live_mask().count_ones() != 2 {
            return Err("Use two live hands from at most six seats.".into());
        }
        let a = root.actor().ok_or("Choose an open turn.")?;
        let b = (root.live_mask() & !(1 << a)).trailing_zeros() as usize;
        let paid = root.committed();
        if [a, b].iter().any(|&i| paid[i] >= s.preflop.game.stacks[i])
            || paid[a] != paid[b]
            || paid.iter().any(|&v| v > paid[a])
        {
            return Err("Both players need chips left and must cover the pot.".into());
        }
        Sizes {
            river: self.river_levels()?,
            ..Sizes::default()
        }
        .last_two(players, [a, b])?;
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let text = serde_json::to_string(&Document {
            turn_study: 1,
            setup: self,
        })
        .map_err(|e| e.to_string())?;
        Self::size(text.len())?;
        Ok(text)
    }

    pub fn from_json(data: &[u8]) -> Result<Self, String> {
        Self::size(data.len())?;
        let doc: Document<Self> =
            crate::from_json(data).map_err(|_| "Check the turn setup and its fields.")?;
        if doc.turn_study != 1 {
            return Err("Unsupported turn study version.".into());
        }
        doc.setup.validate()?;
        Ok(doc.setup)
    }

    fn size(n: usize) -> Result<(), String> {
        if n > Self::MAX_BYTES {
            return Err("Use a turn setup no larger than 64 KiB.".into());
        }
        Ok(())
    }

    pub fn rebuild(&self, stop: &AtomicBool) -> Result<Option<Board>, String> {
        self.validate()?;
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(None);
        }
        let pre = &self.source.preflop;
        let Some(fit) = pre.schedule.solve(&pre.game, &pre.line, stop, |_, _| {})? else {
            return Ok(None);
        };
        self.source.rebuild_turn(&fit.reply, stop, |_| {})
    }
}
