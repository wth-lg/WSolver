//! Blind practice on complete, reached rows of an exact flop comparison.
//! Inspect [Set::batch] for selected, covered and reached mass and each omitted
//! board's status. A drill conditions on just the complete rows of that line.

use super::{Action, Batch, Card, Decision, Engine, Progress, Report, Request, Solved, Spot};
use crate::navigation::{
    Method,
    distribution::{Distribution, Hand},
};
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
    let mut store = Collector {
        limit: max_bytes.min(MAX_BYTES),
        bytes: 0,
        lines: Vec::new(),
    };
    let batch = super::run(
        template,
        boards,
        Request::Practice(&mut store),
        engine,
        max_seconds,
        cancel,
        proceed,
    )?;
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
            paid,
        })
    }
}

pub struct Line<'a> {
    set: &'a Set,
    report: &'a Report,
    boards: &'a [Board],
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
            board_share: self.board.mass / self.line.reached_mass,
            board_index: self.board.index,
        })
    }
}

impl<'a> Line<'a> {
    pub fn support(&self) -> Support {
        Support {
            boards: self.boards.len(),
            hands: self.boards.iter().map(|b| b.hands.len()).sum(),
            reached_mass: self.report.reached_mass,
        }
    }

    /// Two independent draws in [0, 1). Select by flop chance × line reach,
    /// then by the actor's conditional deal share. Both orders put the smallest
    /// masses first so tiny rows survive. Ties use pick order then card IDs.
    /// Exact cumulative boundaries belong to the following interval.
    pub fn deal(&self, board_unit: f64, hand_unit: f64) -> Result<Deal<'a>, Unavailable> {
        let board = pick(self.boards, board_unit, |b| b.mass)?;
        let entry = pick(&board.hands, hand_unit, |e| e.hand.probability)?;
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
            entry,
            method: run.method.as_ref().expect("complete board has a method"),
        })
    }
}

fn pick<T>(items: &[T], unit: f64, mass: impl Fn(&T) -> f64) -> Result<&T, Unavailable> {
    if !(0.0..1.).contains(&unit) {
        return Err(Unavailable::InvalidDraw);
    }
    let total: f64 = items.iter().map(&mass).sum();
    let mut end = 0.;
    items
        .iter()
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

impl Collector {
    pub(super) fn prepare(&mut self, decisions: &[Decision], picks: usize) {
        let headers = decisions.len() * size_of::<Rows>();
        if headers > self.limit {
            return;
        }
        self.bytes = headers;
        self.lines = Vec::with_capacity(decisions.len());
        for d in decisions {
            let bytes = picks * size_of::<Board>();
            self.lines.push(if d.choices.len() < 2 {
                Err(Unavailable::Forced)
            } else if bytes > self.limit - self.bytes {
                Err(Unavailable::MemoryLimit)
            } else {
                self.bytes += bytes;
                Ok(Vec::with_capacity(picks))
            });
        }
    }

    pub(super) fn record(
        &mut self,
        line: usize,
        index: usize,
        chance: f64,
        solved: &Solved,
        dist: Distribution<'_>,
    ) {
        let Some(rows @ Ok(_)) = self.lines.get_mut(line) else {
            return;
        };
        match Board::capture(index, chance, solved, dist, self.limit - self.bytes) {
            Ok(board) => {
                let Ok(boards) = rows else { unreachable!() };
                self.bytes += board.bytes();
                let at = boards.partition_point(|b| b.mass <= board.mass);
                boards.insert(at, board);
            }
            Err(error) => {
                // Discard the entire line, including any previously captured boards.
                let Ok(boards) = rows else { unreachable!() };
                self.bytes -= boards.capacity() * size_of::<Board>()
                    + boards.iter().map(Board::bytes).sum::<usize>();
                *rows = Err(error);
            }
        }
    }
}

impl Board {
    fn bytes(&self) -> usize {
        self.hands.capacity() * size_of::<Entry>() + self.moves.capacity() * size_of::<Move>()
    }

    fn capture(
        index: usize,
        chance: f64,
        solved: &Solved,
        mut dist: Distribution<'_>,
        available: usize,
    ) -> Result<Self, Unavailable> {
        let node = dist.decision;
        let hands = std::mem::take(&mut dist.hands[node.player]);
        let combos = &solved.solution().nodes[node.index].combos;
        let n = hands.iter().filter(|h| h.probability > 0.).count();
        let width = node.choices.len();
        let invalid = Unavailable::MissingValues { board: index };
        if hands.len() != combos.len() || n == 0 {
            return Err(invalid);
        }
        // At most 1,326 private pairs and one column per legal tree action.
        if n * (size_of::<Entry>() + width * size_of::<Move>()) > available {
            return Err(Unavailable::MemoryLimit);
        }
        let mut entries = Vec::with_capacity(n);
        let mut moves = Vec::with_capacity(n * width);
        for (hand, combo) in hands.into_iter().zip(combos) {
            if hand.probability == 0. {
                continue;
            }
            if !(hand.probability > 0. && hand.probability.is_finite())
                || combo.strategy.len() != width
                || combo.ev.len() != width
            {
                return Err(invalid);
            }
            entries.push(Entry {
                hand,
                offset: moves.len(),
            });
            for (&frequency, value) in combo.strategy.iter().zip(&combo.ev) {
                if !(0.0..=1.).contains(&frequency) {
                    return Err(invalid);
                }
                let ev = value.filter(|v| v.is_finite()).ok_or(invalid)?;
                moves.push(Move { frequency, ev });
            }
        }
        entries.sort_unstable_by(|a, b| {
            a.hand
                .probability
                .total_cmp(&b.hand.probability)
                .then_with(|| a.hand.combo.cards.cmp(&b.hand.combo.cards))
        });
        Ok(Self {
            index,
            mass: chance * dist.probability,
            hands: entries,
            moves,
        })
    }
}
