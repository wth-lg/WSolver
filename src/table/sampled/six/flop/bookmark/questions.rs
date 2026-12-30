use super::{
    super::{Assessment, Practice, PriceSource},
    Action, Bookmark, Card, DrillSpot, Study,
};
use chop_solver::equity::combo_index;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, atomic::AtomicBool};

/// One private hand seen by the learner. The first answer alone counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub round: u32,
    pub hand: [Card; 2],
    pub choice: Option<Action>,
}

/// A two-choice drill. Only the last question may be unanswered. The study
/// example belongs to the original explorer and never forces a dealt hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub bookmark: Bookmark,
    pub example: [Card; 2],
    pub questions: Vec<Question>,
}

/// Estimates are recalculated, never trusted to a saved file. The current
/// deal is still at the decision, ready to answer, review or play out.
pub struct Recovered {
    pub study: Arc<Study>,
    pub answers: Vec<Assessment>,
    pub current: Practice,
}

impl Exercise {
    pub const SIZE: usize = 5;

    /// Check the shape without solving or exposing any answers.
    pub fn preview(&self) -> Result<DrillSpot, String> {
        let info = self.bookmark.drill_spot()?;
        let valid = |[a, b]: [Card; 2]| {
            a != b
                && [a, b]
                    .iter()
                    .all(|c| *c < 52 && !self.bookmark.board().contains(c))
        };
        if !valid(self.example) || !(1..=Self::SIZE).contains(&self.questions.len()) {
            return Err("Choose a valid example and one to five questions.".into());
        }
        let mut earlier = None;
        for (i, q) in self.questions.iter().enumerate() {
            if !valid(q.hand)
                || earlier.is_some_and(|n| n >= q.round)
                || q.choice.is_none() && i + 1 != self.questions.len()
                || q.choice.is_some_and(|a| !info.actions.contains(&a))
            {
                return Err("Check the question order, learner cards and first choices.".into());
            }
            earlier = Some(q.round);
        }
        Ok(info)
    }

    /// Rebuild the exact practice deals and score each original answer using
    /// two fresh sets of line-conditioned prices, as on the desktop.
    pub fn recover(&self, threads: usize, stop: &AtomicBool) -> Result<Option<Recovered>, String> {
        let info = self.preview()?;
        let Some(study) = self.bookmark.restore(threads, stop)? else {
            return Ok(None);
        };
        let study = Arc::new(study);
        let mut answers = Vec::new();
        let mut last = None;
        for q in &self.questions {
            let Some(h) = study.practice_at(self.bookmark.decisions(), q.round, None, stop)? else {
                return Ok(None);
            };
            if h.hero() != info.actor || h.cards(h.hero()) != Some(q.hand) {
                return Err("The saved cards differ from the replay. Keep the original and open it with its original build.".into());
            }
            if let Some(action) = q.choice {
                let id = combo_index(q.hand[0], q.hand[1]) as u16;
                let Some(a) =
                    study.assess(h.node().index(), id, action, PriceSource::Line, stop)?
                else {
                    return Ok(None);
                };
                answers.push(a);
            }
            last = Some(h);
        }
        Ok(Some(Recovered {
            study,
            answers,
            current: last.ok_or("Missing practice hand.")?,
        }))
    }
}
