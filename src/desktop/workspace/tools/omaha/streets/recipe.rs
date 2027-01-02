//! The library stores inputs only. Reconstruct the betting game through
//! the editor so the two paths cannot disagree about stack caps or work.
use super::{blinds::Opening, draft::Draft, menus::Sizes, spots::Work, training::Training};
use crate::desktop::model::Compact as Rule;
use serde::{Deserialize, Serialize};
use wsolver::equity::omaha::postflop::{Method, navigation::UpdateOrder};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Start {
    Postflop,
    RaiseCall,
    LimpCheck,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "UpdateOrder", rename_all = "lowercase")]
enum Order {
    Simultaneous,
    Alternating,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Recipe {
    start: Start,
    pub board: String,
    pub pot: u32,
    pub stacks: [u32; 2],
    pub hands: [String; 2],
    pub sizes: [[Sizes; 3]; 3],
    #[serde(rename = "schedule")]
    pub method: Rule,
    #[serde(with = "Order")]
    pub order: UpdateOrder,
    pub rounds: u32,
    pub target: String,
    pub threads: usize,
    pub extended: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub full_work: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub timed: bool,
}

impl Recipe {
    pub fn capture(draft: &Draft) -> Result<Self, String> {
        let (spot, _) = draft.spot()?;
        let mut sizes = [[Sizes::One(0); 3]; 3];
        for (row, fields) in sizes.iter_mut().zip(&draft.sizes) {
            for (index, field) in fields.iter().enumerate() {
                row[index] = Sizes::parse(field, index == 2)
                    .map_err(|why| format!("Check all three streets before saving. {why}"))?;
            }
        }
        if spot.board.chars().any(char::is_control)
            || spot.hands.iter().any(|s| {
                s.chars()
                    .any(|c| c.is_control() && !c.is_ascii_whitespace())
            })
        {
            return Err("Remove control characters from the board and ranges.".into());
        }
        Ok(Self {
            start: match spot.opening {
                None => Start::Postflop,
                Some(Opening::Raise) => Start::RaiseCall,
                Some(Opening::Limp) => Start::LimpCheck,
            },
            board: spot.board,
            pot: spot.game.pot,
            stacks: spot.game.stacks,
            hands: spot.hands,
            sizes,
            method: spot.training.method,
            order: spot.training.order,
            rounds: spot.rounds,
            target: spot.target.to_string(),
            threads: spot.threads,
            extended: spot.work == Work::Turn,
            full_work: spot.work == Work::Full,
            timed: spot.work == Work::Timed,
            local: spot.local_training_bytes.is_some(),
        })
    }

    /// Minimum format that preserves every bet and the selected update rule.
    pub fn version(&self) -> u32 {
        if self.timed {
            5
        } else if self.local || self.full_work || super::draft::large_ranges(&self.hands) {
            4
        } else if matches!(self.method.schedule(), Method::Predictive(_)) {
            3
        } else if self
            .sizes
            .iter()
            .flatten()
            .any(|cell| cell.values().len() > 1)
        {
            2
        } else {
            1
        }
    }

    pub fn work(&self) -> Work {
        if self.timed {
            Work::Timed
        } else if self.full_work {
            Work::Full
        } else if self.extended {
            Work::Turn
        } else {
            Work::Regular
        }
    }

    pub fn opening(&self) -> Option<Opening> {
        match self.start {
            Start::Postflop => None,
            Start::RaiseCall => Some(Opening::Raise),
            Start::LimpCheck => Some(Opening::Limp),
        }
    }

    pub fn draft(&self) -> Result<Draft, String> {
        let draft = Draft {
            opening: self.opening(),
            board: self.board.clone(),
            pot: self.pot.to_string(),
            stacks: self.stacks.map(|n| n.to_string()),
            hands: self.hands.clone(),
            sizes: self.sizes.map(|row| row.map(|p| p.text())),
            training: Training {
                method: self.method,
                order: self.order,
            },
            picker: None,
            rounds: self.rounds.to_string(),
            target: self.target.clone(),
            threads: self.threads.to_string(),
            work: self.work(),
            local: self.local,
        };
        // A blind line determines its own pot and remaining stacks. Do not
        // silently substitute a different ledger or a different work limit.
        if Self::capture(&draft)? != *self {
            return Err("The saved setup no longer matches the betting rules.".into());
        }
        Ok(draft)
    }
}
