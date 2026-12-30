//! A queue contains questions and explicit assumptions, never grade results.
//! Resolve against a fresh replay before changing any desktop state.
use super::{Record, Request, Session};
use crate::history::{Outcome, analysis::Assumptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const INVALID: &str = "Check the saved queue, its time budget and both ranges.";
const MISSING: &str = "A queued hand is missing from this list.";
const CHANGED: &str = "A queued decision no longer matches the cards, chips or play.";
const TOO_LARGE: &str = "This queue is too large to save. Try fewer decisions.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    questions: Vec<Question>,
    seconds: Option<f64>,
    #[serde(default = "default_jobs", skip_serializing_if = "serial")]
    jobs: usize,
}

fn default_jobs() -> usize {
    1
}
fn serial(jobs: &usize) -> bool {
    *jobs == 1
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Question {
    origin: String,
    original_index: usize,
    decision: usize,
    evidence: String,
    assumptions: Assumptions,
}

pub struct Restored {
    pub session: Session,
    pub moved: usize,
    pub jobs: usize,
}

// Room-scoped identity and occurrence. A repeated export must never inherit
// the first playable copy's eligibility by moving up the list.
fn origins(records: &[Record]) -> impl Iterator<Item = (usize, String)> {
    let mut occurrences = HashMap::new();
    records.iter().enumerate().filter_map(move |(i, record)| {
        let id = record.identity()?;
        let count = occurrences.entry(id).or_insert(0usize);
        let key = serde_json::to_string(&(id, *count)).expect("text identifiers");
        *count += 1;
        Some((i, key))
    })
}

// Exact integer amounts through the recorded decision. This representation
// is compared for equality only. No saved action becomes a solver input.
fn evidence(record: &Record, index: usize) -> Result<String, &'static str> {
    let Outcome::Replayed { hand } = &record.outcome else {
        return Err(CHANGED);
    };
    let mut stacks = hand
        .players
        .iter()
        .map(|p| (p.seat, p.stack))
        .collect::<Vec<_>>();
    stacks.sort_unstable();
    let played = record.played.as_ref().map(|p| (p.day.to_string(), &p.zone));
    let table = (
        &hand.table,
        played,
        record.ohh.as_ref().map(|o| &o.start_date_utc),
        hand.button,
        hand.small_blind,
        hand.big_blind,
        stacks,
        hand.hero,
    );
    let review = record.review.as_ref().ok_or(CHANGED)?;
    // The sample queue includes a preflop-only row to teach why a grade
    // can be missing. It must remain that exact ungradable row.
    if review.decisions.is_empty() && index == 0 && hand.streets.len() == 1 {
        let cards = hand
            .players
            .iter()
            .find(|p| Some(p.seat) == hand.hero)
            .and_then(|p| p.cards.as_ref())
            .ok_or(CHANGED)?;
        return serde_json::to_string(&("preflop", table, cards, &hand.streets[0]))
            .map_err(|_| INVALID);
    }
    let d = review.decisions.get(index).ok_or(CHANGED)?;
    let (earlier, rest) = hand
        .streets
        .split_at_checked(d.street as usize)
        .ok_or(CHANGED)?;
    let now = rest.first().ok_or(CHANGED)?;
    let actions = now.actions.get(..=d.line.len()).ok_or(CHANGED)?;
    serde_json::to_string(&(
        table,
        &d.hero_cards,
        earlier,
        d.street,
        &now.board,
        now.pot_start,
        actions,
    ))
    .map_err(|_| INVALID)
}

fn check(a: &Assumptions) -> Result<(), &'static str> {
    let limits = a.limits();
    if !(1..=8).contains(&limits.threads)
        || !(1..=20_000).contains(&limits.max_iterations)
        || !limits.target_exploitability.is_finite()
        || limits.target_exploitability <= 0.
        || [&a.oop_range, &a.ip_range]
            .into_iter()
            .any(|r| r.trim().is_empty() || r.len() > 16 * 1024)
    {
        return Err(INVALID);
    }
    Ok(())
}

impl Draft {
    pub fn jobs(&self) -> usize {
        self.jobs
    }

    pub fn count(&self) -> usize {
        self.questions.len()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=32).contains(&self.count())
            || !(1..=4).contains(&self.jobs)
            || !matches!(self.seconds, None | Some(0.01 | 5. | 30. | 120.))
        {
            return Err(INVALID);
        }
        for q in &self.questions {
            if q.origin.is_empty() || q.evidence.is_empty() {
                return Err(INVALID);
            }
            check(&q.assumptions)?;
        }
        Ok(())
    }

    pub fn capture(
        records: &[Record],
        requests: &[Request],
        seconds: Option<f64>,
        jobs: usize,
    ) -> Result<Self, &'static str> {
        if !(1..=32).contains(&requests.len()) {
            return Err(INVALID);
        }
        let ids: HashMap<_, _> = origins(records).collect();
        let mut questions = Vec::with_capacity(requests.len());
        let mut remaining = 4 * wsolver::MAX_INPUT_BYTES;
        for request in requests {
            check(&request.assumptions)?;
            let original_index = request.hand_index;
            let decision = request.decision_index;
            let origin = ids.get(&original_index).ok_or(MISSING)?;
            let evidence = evidence(&records[original_index], decision)?;
            remaining = remaining
                .checked_sub(origin.len() + evidence.len())
                .ok_or(TOO_LARGE)?;
            questions.push(Question {
                origin: origin.clone(),
                original_index,
                decision,
                evidence,
                assumptions: request.assumptions.clone(),
            });
        }
        let draft = Self {
            questions,
            seconds,
            jobs,
        };
        draft.validate()?;
        Ok(draft)
    }

    pub fn resolve(&self, records: &[Record]) -> Result<Restored, &'static str> {
        self.validate()?;
        let rows: HashMap<_, _> = origins(records).map(|(i, key)| (key, i)).collect();
        let mut requests = Vec::with_capacity(self.count());
        let mut moved = 0;
        for q in &self.questions {
            let &hand_index = rows.get(&q.origin).ok_or(MISSING)?;
            if evidence(&records[hand_index], q.decision)? != q.evidence {
                return Err(CHANGED);
            }
            moved += usize::from(hand_index != q.original_index);
            requests.push(Request {
                hand_index,
                decision_index: q.decision,
                assumptions: q.assumptions.clone(),
            });
        }
        Ok(Restored {
            session: Session {
                requests,
                max_seconds: self.seconds,
            },
            moved,
            jobs: self.jobs,
        })
    }
}
