//! Personal river sets. Keep the displayed ticket until the edit
//! commits. Reload after a stale edit, never replay it on a fresh ticket.
mod codec;
mod disk;

use std::sync::{Arc, atomic::AtomicBool};
use wsolver::play::retry::{Comparison, Drill, Question, drill::Feedback};

pub const CAPACITY: usize = 16;
pub const QUESTIONS: usize = 20;
pub const NAME_LIMIT: usize = 32;
const CLOSE: f32 = 0.01;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Access,
    Busy,
    Stale,
    Cancelled,
    Version,
    Invalid,
    Name,
    NameTaken,
    Full,
    Count,
    Duplicate { first: usize, second: usize },
    ChangedPrices { first: usize, second: usize },
    Phase,
    Column,
    NoMisses,
}

/// Use id for selection across edits, the complete ticket for mutations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    id: u64,
    revision: u64,
    stamp: [u8; 8],
}

impl Ticket {
    pub fn id(self) -> u64 {
        self.id
    }
}

/// Answer takes a zero-based menu column. Restart always uses the full set.
pub enum Action {
    Start,
    Answer(usize),
    Advance,
    Restart,
    RetryMissed,
    Delete,
}

pub enum View<'a> {
    Ready,
    Question(&'a Question),
    Feedback {
        question: &'a Question,
        column: usize,
        feedback: Feedback<'a>,
    },
    Complete {
        misses: usize,
        total_loss_bb: f64,
    },
}

pub struct Book {
    original: Option<Vec<u8>>,
    revision: u64,
    sets: Vec<Set>,
}

#[derive(Clone)]
pub struct Set {
    id: u64,
    name: String,
    items: Arc<[Drill]>,
    run: Option<Run>,
}

#[derive(Clone, Default)]
struct Run {
    // Only a missed-only pass needs the preceding columns, one per item.
    previous: Vec<u8>,
    answers: Vec<u8>,
    feedback: bool,
}

impl Book {
    pub fn load() -> Result<Self, Error> {
        Self::decode(disk::read()?)
    }

    pub fn entries(&self) -> impl Iterator<Item = (Ticket, &Set)> {
        let stamp = self
            .original
            .as_deref()
            .and_then(|b| b.last_chunk())
            .copied()
            .unwrap_or_default();
        self.sets.iter().map(move |s| {
            (
                Ticket {
                    id: s.id,
                    revision: self.revision,
                    stamp,
                },
                s,
            )
        })
    }

    fn check_name(&self, name: &str) -> Result<(), Error> {
        if !super::valid_name(name)
            || name.chars().count() > NAME_LIMIT
            || name.chars().any(|c| c.is_whitespace() && c != ' ')
        {
            return Err(Error::Name);
        }
        if self
            .sets
            .iter()
            .any(|s| s.name.to_lowercase() == name.to_lowercase())
        {
            return Err(Error::NameTaken);
        }
        Ok(())
    }

    /// A draft remains with its caller on failure. Freeze the entire ordered
    /// selection at once. Different sets may deliberately revisit a spot.
    pub fn create(
        &mut self,
        name: &str,
        items: &[Drill],
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        self.check_name(name)?;
        if self.sets.len() >= CAPACITY {
            return Err(Error::Full);
        }
        check_items(items)?;
        self.update(cancel, |next| {
            let items = items
                .iter()
                .map(|d| Drill::decode(&d.encode()).map_err(|_| Error::Invalid))
                .collect::<Result<_, _>>()?;
            next.sets.push(Set {
                id: next.revision,
                name: name.to_owned(),
                items,
                run: None,
            });
            Ok(())
        })
    }

    pub fn apply(
        &mut self,
        ticket: Ticket,
        action: Action,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let i = self
            .entries()
            .position(|(current, _)| current == ticket)
            .ok_or(Error::Stale)?;
        self.update(cancel, |next| {
            if matches!(action, Action::Delete) {
                next.sets.remove(i);
                Ok(())
            } else {
                next.sets[i].play(action)
            }
        })
    }

    fn update(
        &mut self,
        cancel: &AtomicBool,
        edit: impl FnOnce(&mut Self) -> Result<(), Error>,
    ) -> Result<(), Error> {
        disk::check(cancel)?;
        // A newly created archive must not replay tickets from a removed file,
        // even when the name and first questions are identical.
        let revision = if self.original.is_none() {
            disk::stamp()?
        } else {
            self.revision.checked_add(1).ok_or(Error::Invalid)?
        };
        let mut next = Self {
            revision,
            sets: self.sets.clone(),
            original: None,
        };
        edit(&mut next)?;
        let bytes = next.encode();
        disk::save(self.original.as_deref(), &bytes, cancel)?;
        next.original = Some(bytes);
        *self = next;
        Ok(())
    }
}

fn check_items(items: &[Drill]) -> Result<(), Error> {
    if !(1..=QUESTIONS).contains(&items.len()) {
        return Err(Error::Count);
    }
    for (second, item) in items.iter().enumerate() {
        for (first, other) in items[..second].iter().enumerate() {
            match item.compare(other) {
                Comparison::Different => (),
                Comparison::Duplicate => return Err(Error::Duplicate { first, second }),
                Comparison::ChangedPrices => return Err(Error::ChangedPrices { first, second }),
            }
        }
    }
    Ok(())
}

impl Set {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn count(&self) -> usize {
        self.items.len()
    }

    // Full runs visit every item. Derive the subset in original order, even
    // when the previous pass was itself a retry of misses.
    fn order(&self) -> Vec<usize> {
        let Some(run) = &self.run else {
            return (0..self.count()).collect();
        };
        (0..self.count())
            .filter(|&i| run.previous.is_empty() || self.loss(i, run.previous[i]) > CLOSE)
            .collect()
    }

    fn loss(&self, i: usize, column: u8) -> f32 {
        self.items[i]
            .score(column.into())
            .expect("validated answer")
            .selected
            .loss
    }

    pub fn missed_only(&self) -> bool {
        self.run.as_ref().is_some_and(|r| !r.previous.is_empty())
    }

    /// Committed answers (including visible feedback) and current pass length.
    pub fn progress(&self) -> (usize, usize) {
        (
            self.run.as_ref().map_or(0, |r| r.answers.len()),
            self.order().len(),
        )
    }

    /// The only pre-answer payload is a blind Question. The summary counts
    /// only losses strictly over 0.01 bb as misses.
    pub fn resume(&self) -> View<'_> {
        let Some(run) = &self.run else {
            return View::Ready;
        };
        let order = self.order();
        let n = run.answers.len();
        if run.feedback {
            let item = &self.items[order[n - 1]];
            let column = run.answers[n - 1] as usize;
            View::Feedback {
                question: item.question(),
                column,
                feedback: item.score(column).expect("validated answer"),
            }
        } else if let Some(&i) = order.get(n) {
            View::Question(self.items[i].question())
        } else {
            let mut misses = 0;
            let mut total_loss_bb = 0.;
            for (i, &col) in order.into_iter().zip(&run.answers) {
                let loss = self.loss(i, col);
                misses += usize::from(loss > CLOSE);
                total_loss_bb += f64::from(loss);
            }
            View::Complete {
                misses,
                total_loss_bb,
            }
        }
    }

    fn play(&mut self, action: Action) -> Result<(), Error> {
        match (action, self.resume()) {
            (Action::Start, View::Ready) => self.run = Some(Run::default()),
            (_, View::Ready) => return Err(Error::Phase),
            (Action::Restart, _) => self.run = Some(Run::default()),
            (Action::Answer(column), View::Question(q)) => {
                if column >= q.choices.len() {
                    return Err(Error::Column);
                }
                let run = self.run.as_mut().unwrap();
                run.answers.push(column as u8);
                run.feedback = true;
            }
            (Action::Advance, View::Feedback { .. }) => self.run.as_mut().unwrap().feedback = false,
            (Action::RetryMissed, View::Complete { misses, .. }) => {
                if misses == 0 {
                    return Err(Error::NoMisses);
                }
                let order = self.order();
                let run = self.run.as_mut().unwrap();
                if run.previous.is_empty() {
                    run.previous = std::mem::take(&mut run.answers);
                } else {
                    for (i, col) in order.into_iter().zip(run.answers.drain(..)) {
                        run.previous[i] = col;
                    }
                }
            }
            _ => return Err(Error::Phase),
        }
        Ok(())
    }
}
