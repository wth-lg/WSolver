use super::super::{
    Betting, Limits, Method, Prepared, Progress, Schedule, Solution, Stop, TrainOptions, Value,
    deals, navigation::UpdateOrder,
};
use super::{Candidate, Openings, Seat};
use crate::pot_limit::Action;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
pub struct Options<M = Schedule> {
    /// Per candidate, including terminals.
    pub max_nodes: usize,
    pub layout: Limits,
    pub training: TrainOptions<M>,
    pub order: UpdateOrder,
    /// Soft deadline across the comparison, excluding the supplied deal plan.
    /// The current round and its evaluation can run over.
    pub total_time: Duration,
}

#[derive(Clone, Copy, Debug)]
pub struct Measurement {
    /// Both players' net ticks from the start of the spot. For IP this
    /// includes lines where OOP bets instead of checking.
    pub seats: [Value; 2],
    /// Fraction betting at any offered price when the opening is reached. Absent for the
    /// check-only reference and when the opponent never checks.
    pub bet_fraction: Option<f64>,
    pub gap_pct: f64,
    pub iterations: u32,
    pub stopped: Stop,
}

#[derive(Debug)]
pub struct Row {
    pub candidate: Candidate,
    pub result: Result<Measurement, String>,
}

#[derive(Debug)]
pub struct Report {
    pub seat: Seat,
    pub current: usize,
    pub omitted: Vec<u8>,
    pub rows: Vec<Row>,
    pub target_pct: Option<f64>,
    pub elapsed: Duration,
}

impl Openings {
    /// Train a fresh strategy for each candidate using one exact chance plan.
    /// Memory and work limits apply to each game separately. Drop each
    /// strategy, index and betting tree before starting the next one.
    /// Progress gives the zero-based candidate index and completed rounds.
    /// Cancellation discards the entire report. A failed candidate keeps its
    /// error and leaves other games available for inspection.
    pub fn compare(
        self,
        deals: &deals::Plan,
        options: Options<impl Into<Method> + Copy>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(usize, u32) + Send,
    ) -> Option<Report> {
        let start = Instant::now();
        let mut rows = Vec::with_capacity(self.candidates.len());
        for (i, candidate) in self.candidates.into_iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            notify(i, 0);
            let result = options
                .solve(deals, self.seat, &candidate, start, cancel, |p| {
                    notify(i, p.iterations)
                })
                .transpose()?;
            rows.push(Row { candidate, result });
        }
        (!cancel.load(Ordering::Relaxed)).then(|| Report {
            seat: self.seat,
            current: self.current,
            omitted: self.omitted,
            rows,
            target_pct: options.training.target_pct,
            elapsed: start.elapsed(),
        })
    }
}

impl<M: Copy + Into<Method>> Options<M> {
    fn solve(
        self,
        deals: &deals::Plan,
        seat: Seat,
        candidate: &Candidate,
        start: Instant,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Measurement>, String> {
        let remaining = || {
            self.total_time
                .checked_sub(start.elapsed())
                .filter(|d| !d.is_zero())
                .ok_or("Comparison time limit reached.")
        };
        remaining()?;
        let tree = Betting::new(&candidate.game, self.max_nodes)?;
        let Some(game) = Prepared::new(&tree, deals, self.layout, cancel)? else {
            return Ok(None);
        };
        let mut train = self.training;
        let left = remaining()?;
        train.time_limit = Some(train.time_limit.map_or(left, |limit| limit.min(left)));
        let Some(solution) = (match self.order {
            UpdateOrder::Simultaneous => game.train(train, cancel, notify),
            UpdateOrder::Alternating => game.train_alternating(train, cancel, notify),
        })?
        else {
            return Ok(None);
        };
        let bet_fraction = if candidate.chips == 0 {
            None
        } else {
            fraction(&game, &solution, seat, &candidate.amounts)?
        };
        Ok(Some(Measurement {
            seats: solution.report.seats,
            bet_fraction,
            gap_pct: solution.report.gap_pct,
            iterations: solution.iterations,
            stopped: solution.stopped,
        }))
    }
}

fn fraction(
    game: &Prepared<'_>,
    solution: &Solution,
    seat: Seat,
    amounts: &[u32],
) -> Result<Option<f64>, &'static str> {
    let root = game.tree().root();
    let node = match seat {
        Seat::Oop => root,
        Seat::Ip => root.play(0, Action::Check)?,
    };
    let columns = amounts
        .iter()
        .map(|&n| {
            node.choices()
                .position(|(a, _)| a == Action::Bet(n))
                .ok_or("Opening amount missing from the tree.")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut total = 0.;
    let mut betting = 0.;
    for row in game.rows(node.index()).ok_or("Missing opening hands.")? {
        let weight = solution
            .report
            .row(row.index)
            .ok_or("Missing opening reach.")?
            .reach();
        total += weight;
        let policy = &solution.strategy[row.cells.clone()];
        betting += weight * columns.iter().map(|&i| policy[i]).sum::<f64>();
    }
    Ok((total > 0.).then(|| betting / total))
}
