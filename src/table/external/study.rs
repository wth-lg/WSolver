//! Portable inputs for a decision. Recompute on the destination machine.
//! No profile rows, prices or private cards are serialized.
use super::{Action, Game, Options, Plan, Position, Refit, Schedule};
use serde::{Deserialize, Serialize};

/// Reproducible preflop setup. The opening and reply counts are explicit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub game: Game,
    pub line: Vec<Action>,
    pub schedule: Schedule,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    preflop: u32,
    study: Study,
}

impl Study {
    pub const MAX_BYTES: usize = 16 * 1024;

    /// Check every move and allow enough fresh deals for every possible
    /// retraining step. The sparse table may still fill while solving.
    pub fn validate(&self) -> Result<Position<'_>, String> {
        let mut p = Position::new(&self.game)?;
        for (i, &a) in self.line.iter().enumerate() {
            p=p.play(p.actor().ok_or("An action follows the end of the hand.")?,a).map_err(|_|format!("Move {} is unavailable. Check the raise sizes, stack sizes and earlier moves.",i+1))?;
        }
        if p.actor().is_none() {
            return Err("Choose a move before preflop betting ends.".into());
        }
        let s = self.schedule;
        let first = Plan::new(&self.game, s.opening)?;
        let count = if s.refit == Refit::Never {
            self.line.len().min(1)
        } else {
            self.line.len()
        };
        Plan::new(
            &self.game,
            Options {
                rule: s.reply_rule,
                batches: s.reply_batches,
                start: s.opening.start + first.deals * count as u64,
                ..s.opening
            },
        )?;
        Ok(p)
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let text = serde_json::to_string_pretty(&File {
            preflop: 1,
            study: self.clone(),
        })
        .map_err(|e| e.to_string())?;
        Self::size(text.len())?;
        Ok(text)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        Self::size(bytes.len())?;
        let file: File =
            serde_json::from_slice(bytes).map_err(|_| "Check the preflop setup and its fields.")?;
        if file.preflop != 1 {
            return Err("Unsupported version of the preflop setup.".into());
        }
        file.study.validate()?;
        Ok(file.study)
    }

    fn size(n: usize) -> Result<(), String> {
        if n > Self::MAX_BYTES {
            return Err("Use a preflop setup no larger than 16 KiB.".into());
        }
        Ok(())
    }
}
