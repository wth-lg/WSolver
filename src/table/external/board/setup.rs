//! Portable solve inputs. No private strategy arrays, hidden cards,
//! random draws or cached prices are included.
use super::{Action, Card, Config, Level, Sizes, Street, Tree};
use crate::table::external::{Position, Study};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoundSetup {
    pub levels: Vec<Level>,
    pub config: Config,
    pub moves: Vec<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardStudy {
    pub preflop: Study,
    pub close: Action,
    pub board: Vec<Card>,
    /// An example hand shown in the viewer. It does not condition play.
    pub example: [Card; 2],
    /// Flop first. The last street ends at the current decision.
    pub rounds: Vec<RoundSetup>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    board_study: u32,
    setup: T,
}

impl BoardStudy {
    pub const MAX_BYTES: usize = 32 * 1024;
    pub const MAX_NODES: usize = 20_000;

    /// Replay each betting prefix with the sizes that were available
    /// then. Range support and the training budget are checked again
    /// when fitting, once the earlier private weights are available.
    pub fn validate(&self) -> Result<(), String> {
        self.replay_public().map(|_| ())
    }

    pub(in crate::table) fn replay_public(&self) -> Result<(Tree, usize), String> {
        if !(3..=5).contains(&self.board.len()) || self.rounds.len() + 2 != self.board.len() {
            return Err("Use one round per street, starting with three flop cards.".into());
        }
        let mut seen = 0u64;
        for &card in self.board.iter().chain(&self.example) {
            if card >= 52 || seen & (1 << card) != 0 {
                return Err("Use different cards on the board and in the example hand.".into());
            }
            seen |= 1 << card;
        }
        let game = &self.preflop.game;
        self.preflop.validate()?;
        let mut p = Position::new(game)?;
        let mut line = Vec::new();
        for &m in self.preflop.line.iter().chain([&self.close]) {
            let seat = p
                .actor()
                .ok_or("Betting already ended before the closing move.")?;
            line.push((seat, m));
            p = p.play(seat, m)?;
        }
        if p.actor().is_some() {
            return Err("Finish the preflop betting before dealing.".into());
        }
        let mut sizes = Sizes::default();
        for (i, round) in self.rounds.iter().enumerate() {
            round.config.check_limits()?;
            let street = [Street::Flop, Street::Turn, Street::River][i];
            match street {
                Street::Flop => sizes.flop = round.levels.clone(),
                Street::Turn => sizes.turn = round.levels.clone(),
                Street::River => sizes.river = round.levels.clone(),
                Street::Preflop => unreachable!(),
            }
            let tree = Tree::at_street_with_sizes(game, &sizes, &line, street, Self::MAX_NODES)?;
            let mut node = tree.root();
            for &m in &round.moves {
                let s = node
                    .actor()
                    .ok_or("There is a move after this betting round ended.")?;
                node = node.play(s, m)?;
                line.push((s, m));
            }
            if node.actor().is_some() != (i + 1 == self.rounds.len()) {
                return Err(
                    "Finish every earlier round and stop at an open decision on the last street."
                        .into(),
                );
            }
            if i + 1 == self.rounds.len() {
                let index = node.index();
                return Ok((tree, index));
            }
        }
        unreachable!("validated at least one betting round")
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        let text = serde_json::to_string(&Document {
            board_study: 1,
            setup: self,
        })
        .map_err(|e| e.to_string())?;
        Self::size(text.len())?;
        Ok(text)
    }

    pub fn from_json(data: &[u8]) -> Result<Self, String> {
        Self::size(data.len())?;
        let doc: Document<Self> =
            serde_json::from_slice(data).map_err(|_| "Check the board study text and fields.")?;
        if doc.board_study != 1 {
            return Err("Unsupported board study version.".into());
        }
        doc.setup.validate()?;
        Ok(doc.setup)
    }

    fn size(len: usize) -> Result<(), String> {
        if len > Self::MAX_BYTES {
            return Err("Use a board study no larger than 32 KiB.".into());
        }
        Ok(())
    }
}
