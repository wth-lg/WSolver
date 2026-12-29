//! Blind practice on complete, reached rows of an exact flop comparison.
//! Inspect [Set::batch] for selected, covered and reached mass and each omitted
//! board's status. A drill conditions on just the complete rows of that line.
//! If any such row cannot fit or lacks even one action price, [Set::line]
//! refuses that line. Other reports stay available.
//!
//! ```
//! use wsolver::reports::flops::strategy::{Engine, drill};
//! let spot = wsolver::from_json(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),
//!     "/examples/flop.json"))).unwrap();
//! let boards = [[0, 5, 10], [0, 31, 34]];
//! let set = drill::compare_all(&spot, &boards, Engine::Native, 60.,
//!     drill::MAX_BYTES, &false.into(), |_| true).unwrap();
//! let reply = set.line(&["allin"]).unwrap();
//! let deal = reply.deal(0.4, 0.7).unwrap();
//! // Send only the question to the blind view.
//! assert_eq!(deal.question.price, 10.);
//! let answer = deal.answer("call").unwrap();
//! assert!(answer.loss >= 0.);
//! ```

mod store;

use super::{Action, Batch, Card, Engine, Progress, Report, Request, Spot};
use crate::navigation::{Method, distribution::Hand};
use std::sync::atomic::AtomicBool;

/// Hard limit for extra practice storage, independent of the solver budget.
pub const MAX_BYTES: usize = 8 << 20;

/// Run [super::compare_all] with optional practice storage for every decision.
/// `max_bytes` is capped at [MAX_BYTES]. It covers additional vector payloads,
/// excluding allocator overhead. Zero still returns the comparison. The same
/// cooperative clock and cancellation rules apply, including finishing the
/// projection of an already measured board.
pub fn compare_all(
    template: &Spot,
    boards: &[[Card; 3]],
    engine: Engine,
    max_seconds: f64,
    max_bytes: usize,
    cancel: &AtomicBool,
    proceed: impl FnMut(Progress) -> bool,
) -> Result<Set, String> {
    collect(template, max_bytes, |store| {
        super::run(
            template,
            boards,
            Request::Practice(store),
            super::Source::Live(engine, None),
            max_seconds,
            cancel,
            proceed,
        )
    })
}

pub(super) fn collect(
    template: &Spot,
    max_bytes: usize,
    run: impl FnOnce(&mut Collector) -> Result<Batch, String>,
) -> Result<Set, String> {
    let mut store = Collector {
        limit: max_bytes.min(MAX_BYTES),
        bytes: 0,
        lines: Vec::new(),
    };
    let batch = run(&mut store)?;
    Ok(Set {
        batch,
        store,
        pot: template.pot,
        stack: template.stack,
    })
}

/// Keeps summaries and practice rows together without retaining trees or solves.
pub struct Set {
    batch: Batch,
    store: Collector,
    pot: f32,
    stack: f32,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Unavailable {
    UnknownLine,
    Forced,
    NoCompleteBoards,
    MemoryLimit,
    /// A positive-share hand lacks a usable mix or a price, even for an
    /// action the reported policy never takes. No subset is substituted.
    MissingValues {
        board: usize,
    },
    InvalidDraw,
}

impl Set {
    pub fn batch(&self) -> &Batch {
        &self.batch
    }

    pub fn into_batch(self) -> Batch {
        self.batch
    }

    /// Additional retained vector payload in bytes.
    pub fn bytes(&self) -> usize {
        self.store.bytes
    }

    /// Canonical action keys, or an empty slice for the flop start.
    pub fn line(&self, keys: &[&str]) -> Result<Line<'_>, Unavailable> {
        let reports = &self.batch.reports;
        let i = reports
            .iter()
            .position(|r| r.line == keys)
            .ok_or(Unavailable::UnknownLine)?;
        let report = &reports[i];
        if report.actions.len() < 2 {
            return Err(Unavailable::Forced);
        }
        if report.mean.is_none() {
            return Err(Unavailable::NoCompleteBoards);
        }
        let boards = self
            .store
            .lines
            .get(i)
            .ok_or(Unavailable::MemoryLimit)?
            .as_ref()
            .map_err(|e| *e)?;
        let mut paid = [0.; 2];
        for (step, key) in keys.iter().enumerate() {
            let prior = self
                .batch
                .report(&keys[..step])
                .ok_or(Unavailable::UnknownLine)?;
            let (_, action) = prior
                .actions
                .iter()
                .find(|(k, _)| k == key)
                .ok_or(Unavailable::UnknownLine)?;
            paid[prior.player] = action.amount;
        }
        Ok(Line {
            set: self,
            report,
            boards,
            included: [true; super::MAX_BOARDS],
            reached_mass: report.reached_mass,
            paid,
        })
    }
}

/// Cloning copies the board selection and borrows the same immutable prices.
#[derive(Clone)]
pub struct Line<'a> {
    set: &'a Set,
    report: &'a Report,
    boards: &'a [Board],
    included: [bool; super::MAX_BOARDS],
    reached_mass: f64,
    paid: [f32; 2],
}

#[derive(Debug)]
pub struct Support {
    pub boards: usize,
    /// Count of distinct (physical flop, acting hand) pairs.
    pub hands: usize,
    /// Joint probability of a complete board and this decision, before conditioning.
    pub reached_mass: f64,
}

/// Only the information visible before answering. Amounts are in bb.
#[derive(Debug)]
pub struct Question<'a> {
    pub board: [Card; 3],
    pub cards: [Card; 2],
    pub line: &'a [String],
    /// 0 for OOP, 1 for IP.
    pub player: usize,
    pub pot: f32,
    pub behind: [f32; 2],
    /// Additional chips to call, zero when checking is legal.
    pub price: f32,
    /// Exact keys and actions with street-total amounts.
    pub actions: &'a [(String, Action)],
}

pub struct Deal<'a> {
    pub question: Question<'a>,
    line: &'a Report,
    board: &'a Board,
    board_share: f64,
    entry: &'a Entry,
    method: &'a Method,
}

#[derive(Debug)]
pub struct Move {
    pub frequency: f32,
    /// Measured bb from flop start with the reported continuation.
    pub ev: f32,
}

#[derive(Debug)]
pub struct Answer<'a> {
    /// Aligned with [Question::actions].
    pub moves: &'a [Move],
    pub chosen: usize,
    pub best_ev: f32,
    /// Best measured action EV minus the selected EV in bb.
    pub loss: f64,
    /// Starting weight, own path reach and blocker-adjusted conditional share.
    pub hand: &'a Hand,
    pub method: &'a Method,
    pub measurement: &'a super::Measurement,
    /// Flop chance times line reach, divided by [Support::reached_mass].
    pub board_share: f64,
    /// Index into the report rows and batch runs.
    pub board_index: usize,
}

impl<'a> Deal<'a> {
    /// Reject keys outside this exact decision.
    pub fn answer(&self, key: &str) -> Option<Answer<'a>> {
        let chosen = self.line.actions.iter().position(|(k, _)| k == key)?;
        let offset = self.entry.offset;
        let moves = &self.board.moves[offset..offset + self.line.actions.len()];
        let best_ev = moves.iter().map(|a| a.ev).fold(f32::NEG_INFINITY, f32::max);
        Some(Answer {
            moves,
            chosen,
            best_ev,
            loss: f64::from(best_ev) - f64::from(moves[chosen].ev),
            hand: &self.entry.hand,
            method: self.method,
            measurement: self.line.rows[self.board.index].measurement.as_ref()?,
            board_share: self.board_share,
            board_index: self.board.index,
        })
    }
}

impl<'a> Line<'a> {
    /// Narrow this view to matching physical flops. Each eligible board is
    /// tested once. Hand shares within a board and the original set are unchanged.
    pub fn retain_boards(
        mut self,
        keep: impl Fn(&super::Flop) -> bool,
    ) -> Result<Self, Unavailable> {
        for b in self.boards {
            if self.included[b.index] {
                self.included[b.index] = keep(&self.report.rows[b.index].flop);
            }
        }
        let total = self.selected().map(|b| b.mass).sum();
        if total == 0. {
            return Err(Unavailable::NoCompleteBoards);
        }
        self.reached_mass = total;
        Ok(self)
    }

    fn selected(&self) -> impl Iterator<Item = &'a Board> + Clone {
        self.boards.iter().filter(|b| self.included[b.index])
    }

    pub fn support(&self) -> Support {
        Support {
            boards: self.selected().count(),
            hands: self.selected().map(|b| b.hands.len()).sum(),
            reached_mass: self.reached_mass,
        }
    }

    /// Two independent draws in [0, 1). Select by flop chance × line reach,
    /// then by the actor's conditional deal share. Both orders put the smallest
    /// masses first so tiny rows survive. Ties use pick order then card IDs.
    /// Exact cumulative boundaries belong to the following interval. A
    /// finite-resolution random source can miss very narrow intervals.
    pub fn deal(&self, board_unit: f64, hand_unit: f64) -> Result<Deal<'a>, Unavailable> {
        let board = pick(self.selected(), board_unit, |b| b.mass)?;
        let entry = pick(board.hands.iter(), hand_unit, |e| e.hand.probability)?;
        let run = &self.set.batch.runs[board.index];
        let player = self.report.player;
        let question = Question {
            board: run.cards,
            cards: entry.hand.combo.cards,
            line: &self.report.line,
            player,
            pot: self.set.pot + self.paid[0] + self.paid[1],
            behind: self.paid.map(|x| self.set.stack - x),
            price: self.paid[1 - player] - self.paid[player],
            actions: &self.report.actions,
        };
        Ok(Deal {
            question,
            line: self.report,
            board,
            board_share: board.mass / self.reached_mass,
            entry,
            method: run.method.as_ref().expect("complete board has a method"),
        })
    }
}

fn pick<'a, T: 'a>(
    mut items: impl Iterator<Item = &'a T> + Clone,
    unit: f64,
    mass: impl Fn(&T) -> f64,
) -> Result<&'a T, Unavailable> {
    if !(0.0..1.).contains(&unit) {
        return Err(Unavailable::InvalidDraw);
    }
    let total: f64 = items.clone().map(&mass).sum();
    let mut end = 0.;
    items
        .find(|item| {
            end += mass(item);
            unit < end / total
        })
        .ok_or(Unavailable::NoCompleteBoards)
}

struct Entry {
    hand: Hand,
    offset: usize,
}

struct Board {
    index: usize,
    mass: f64,
    hands: Vec<Entry>,
    moves: Vec<Move>,
}

type Rows = Result<Vec<Board>, Unavailable>;

pub(super) struct Collector {
    limit: usize,
    bytes: usize,
    lines: Vec<Rows>,
}
