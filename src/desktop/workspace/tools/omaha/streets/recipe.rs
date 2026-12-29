//! The library stores inputs only. Reconstruct the betting game through
//! the editor so the two paths cannot disagree about stack caps or work.
use super::{blinds::Opening, draft::Draft, training::Training};
use serde::{Deserialize, Serialize};
use wsolver::equity::omaha::postflop::{Schedule, navigation::UpdateOrder};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Start {
    Postflop,
    RaiseCall,
    LimpCheck,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Schedule", rename_all = "kebab-case")]
enum Weights {
    Stock,
    #[serde(rename = "hs-15")]
    Hs15,
    #[serde(rename = "hs-30")]
    Hs30,
    CfrPlus,
    DcfrPlus,
    Dcfr,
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
    pub sizes: [[u8; 3]; 3],
    #[serde(with = "Weights")]
    pub schedule: Schedule,
    #[serde(with = "Order")]
    pub order: UpdateOrder,
    pub rounds: u32,
    pub target: String,
    pub threads: usize,
    pub extended: bool,
}

impl Recipe {
    pub fn capture(draft: &Draft) -> Result<Self, String> {
        let (spot, _) = draft.spot()?;
        let mut sizes = [[0; 3]; 3];
        for (output, input) in sizes.iter_mut().flatten().zip(draft.sizes.iter().flatten()) {
            *output = input
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|&v| v <= 100)
                .ok_or("Check the sizes for all three streets before saving.")?;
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
            schedule: spot.training.schedule,
            order: spot.training.order,
            rounds: spot.rounds,
            target: spot.target.to_string(),
            threads: spot.threads,
            extended: spot.extended,
        })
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
            sizes: self.sizes.map(|row| row.map(|p| p.to_string())),
            training: Training {
                schedule: self.schedule,
                order: self.order,
            },
            picker: None,
            rounds: self.rounds.to_string(),
            target: self.target.clone(),
            threads: self.threads.to_string(),
            extended: self.extended,
        };
        // A blind line determines its own pot and remaining stacks. Do not
        // silently substitute a different ledger or a different work limit.
        if Self::capture(&draft)? != *self {
            return Err("The saved setup no longer matches the betting rules.".into());
        }
        Ok(draft)
    }
}
