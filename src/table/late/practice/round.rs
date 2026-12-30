//! Short, deliberately varied study rounds. The distribution of questions
//! is different from the frequency of these hands at the poker table.

use super::{Exercise, Prices};
use std::hash::{DefaultHasher, Hash, Hasher};

const LENGTH: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub node: usize,
    pub actor: usize,
    pub class: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    pub exercise: Exercise,
    /// Column chosen in the original chart's action order.
    pub picked: usize,
}

impl Answer {
    pub fn matched(self) -> bool {
        self.picked == self.exercise.column
    }
}

#[derive(Clone, Copy)]
struct Item {
    exercise: Exercise,
    columns: usize,
}

pub struct Drill {
    decision: Option<usize>,
    bank: Vec<Item>,
    recent: Vec<usize>,
    round: Vec<Item>,
    cursor: usize,
    answers: Vec<Answer>,
}

impl Prices {
    /// Build a six-hand round from [Prices::practice]. A shuffle key
    /// reproduces the same questions within a build, independent of workers.
    pub fn drill(&self, confirmation: &Self, key: u64) -> Result<Drill, &'static str> {
        let bank = self
            .practice(confirmation)?
            .into_iter()
            .map(|exercise| Item {
                columns: self.chart(exercise.node).unwrap().actions.len(),
                exercise,
            })
            .collect();
        let mut drill = Drill {
            decision: None,
            bank,
            recent: vec![],
            round: vec![],
            cursor: 0,
            answers: Vec::with_capacity(LENGTH),
        };
        drill.deal(key)?;
        Ok(drill)
    }
}

impl Drill {
    /// Number of eligible starting classes at one decision in this bank.
    pub fn count_at(&self, node: usize) -> usize {
        self.bank
            .iter()
            .filter(|item| item.exercise.node == node)
            .count()
    }

    /// If every eligible example has the same answer, report it after
    /// a completed round so results can explain the selection.
    pub fn only_answer(&self) -> Option<crate::table::Action> {
        if self.current().is_some() {
            return None;
        }
        let action = self.bank.first()?.exercise.action;
        self.bank
            .iter()
            .all(|x| x.exercise.action == action)
            .then_some(action)
    }

    /// Make a separate round for one decision. Prefer other classes to the
    /// hand just seen on the chart. Take up to six and include different
    /// passing actions when available. A position can have only one kind
    /// of answer. This selection is deliberately different from deal reach.
    pub fn at_decision(&self, node: usize, shown: usize, key: u64) -> Result<Self, &'static str> {
        let bank: Vec<_> = self
            .bank
            .iter()
            .copied()
            .filter(|x| x.exercise.node == node)
            .collect();
        if bank.is_empty() {
            return Err("No practice hands passed both runs at this decision.");
        }
        let mut d = Self {
            bank,
            recent: vec![shown],
            round: Vec::new(),
            cursor: 0,
            answers: Vec::with_capacity(LENGTH),
            decision: Some(node),
        };
        d.deal(key)?;
        Ok(d)
    }

    /// The only allowed decision, or None for the mixed six-hand round.
    pub fn decision(&self) -> Option<usize> {
        self.decision
    }

    fn deal_decision(&mut self, key: u64) {
        let shuffle = |x: &Item, stage: u8| {
            let mut h = DefaultHasher::new();
            (key, stage, x.exercise.node, x.exercise.class).hash(&mut h);
            h.finish()
        };
        let mut pool = self.bank.clone();
        pool.sort_by_cached_key(|x| shuffle(x, 0));
        let mut chosen = Vec::<Item>::with_capacity(LENGTH);
        for repeat in [false, true] {
            for vary in [true, false] {
                for &item in &pool {
                    if chosen.len() == LENGTH {
                        break;
                    }
                    let e = item.exercise;
                    if self.recent.contains(&e.class) == repeat
                        && !chosen.iter().any(|x| {
                            x.exercise.class == e.class || (vary && x.exercise.action == e.action)
                        })
                    {
                        chosen.push(item);
                    }
                }
            }
        }
        // The selection order would reveal which questions have different answers.
        chosen.sort_by_cached_key(|x| shuffle(x, 1));
        self.start(chosen);
    }

    fn start(&mut self, chosen: Vec<Item>) {
        self.recent = chosen.iter().map(|x| x.exercise.class).collect();
        self.round = chosen;
        self.answers.clear();
        self.cursor = 0;
    }

    /// Number of questions, including those already answered. A retry
    /// includes only the mistakes from the just-completed attempt.
    pub fn count(&self) -> usize {
        self.round.len()
    }
    pub fn pool_size(&self) -> usize {
        self.bank.len()
    }
    /// Zero-based question position. Equal to [Self::count] at the end.
    pub fn position(&self) -> usize {
        self.cursor
    }
    pub fn current(&self) -> Option<Prompt> {
        let e = self.round.get(self.cursor)?.exercise;
        Some(Prompt {
            node: e.node,
            actor: e.actor,
            class: e.class,
        })
    }
    /// Contains the current question only after an accepted answer.
    pub fn answers(&self) -> &[Answer] {
        &self.answers
    }
    pub fn feedback(&self) -> Option<Answer> {
        self.answers.get(self.cursor).copied()
    }
    pub fn score(&self) -> usize {
        self.answers.iter().filter(|x| x.matched()).count()
    }

    /// Commit once. Invalid columns, double submissions and late
    /// submissions do not affect progress.
    pub fn answer(&mut self, picked: usize) -> bool {
        let Some(item) = self.round.get(self.cursor) else {
            return false;
        };
        if picked >= item.columns || self.feedback().is_some() {
            return false;
        }
        self.answers.push(Answer {
            exercise: item.exercise,
            picked,
        });
        true
    }

    pub fn advance(&mut self) -> bool {
        if self.feedback().is_none() {
            return false;
        }
        self.cursor += 1;
        true
    }

    pub fn retry_misses(&mut self) -> bool {
        if self.current().is_some() || self.score() == self.count() {
            return false;
        }
        self.round = self
            .round
            .iter()
            .zip(&self.answers)
            .filter_map(|(&item, a)| (!a.matched()).then_some(item))
            .collect();
        self.cursor = 0;
        self.answers.clear();
        true
    }

    /// Start a new set after completing a round. A mixed drill avoids all
    /// six previous classes even after retrying. A single decision uses
    /// all available fresh classes before repeating. Errors keep progress.
    pub fn deal(&mut self, key: u64) -> Result<(), &'static str> {
        if self.current().is_some() {
            return Err("Finish the current round first.");
        }
        if self.decision.is_some() {
            self.deal_decision(key);
            return Ok(());
        }
        let mut pool = self
            .bank
            .iter()
            .filter(|x| !self.recent.contains(&x.exercise.class))
            .copied()
            .collect::<Vec<_>>();
        // Bound work even on tiny or skewed practice pools. Order candidates
        // by the shuffle key, then enforce four different lines, three types
        // of move, and exactly two questions for each of the three seats.
        for attempt in 0..16 {
            pool.sort_by_cached_key(|x| {
                let mut h = DefaultHasher::new();
                (key, attempt, x.exercise.node, x.exercise.class).hash(&mut h);
                h.finish()
            });
            let mut chosen = Vec::<Item>::with_capacity(LENGTH);
            let mut lines = Vec::new();
            let mut moves = Vec::new();
            for &item in &pool {
                let e = item.exercise;
                if chosen.iter().any(|x| x.exercise.class == e.class)
                    || chosen
                        .iter()
                        .filter(|x| x.exercise.actor == e.actor)
                        .count()
                        >= 2
                    || chosen
                        .iter()
                        .filter(|x| x.exercise.action == e.action)
                        .count()
                        >= 3
                {
                    continue;
                }
                chosen.push(item);
                if !lines.contains(&e.node) {
                    lines.push(e.node);
                }
                if !moves.contains(&e.action) {
                    moves.push(e.action);
                }
                if chosen.len() == LENGTH {
                    break;
                }
            }
            if chosen.len() == LENGTH && lines.len() >= 4 && moves.len() >= 3 {
                self.start(chosen);
                return Ok(());
            }
        }
        Err("Too few distinct hands for a varied round. Keep exploring the charts.")
    }
}
