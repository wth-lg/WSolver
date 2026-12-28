//! Hold'em chance reports. See [flops] for preflop ranges.
//! [runouts] compares next-card equities and optional Native root solves.
//! [decisions] compares one next-street decision with the parent engine.
//!
//! Probabilities and exact showdown equities condition on the parent reports,
//! even if the parent missed its target. Fresh next-street solves can differ
//! from the parent's continuation.

mod count;
pub mod decisions;
pub mod flops;
pub mod sizes;
mod strategy;

use crate::{
    Stop, equity,
    navigation::{Action, Solved},
};
use chop_solver::cards::Card;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
pub struct Budget<'a> {
    /// Child exploitability target as a percentage of its starting pot.
    pub target_pct: f32,
    pub max_iterations: u32,
    /// Per child, also limited by the report's remaining time.
    pub max_seconds: f64,
    /// Per child, in MiB. The native estimate covers the tree and solver tables.
    pub max_memory_mb: usize,
    /// None solves every card. A mask restricts strategy only, never equity.
    pub cards: Option<&'a [Card]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    pub threads: usize,
    /// Cooperative wall-clock budget for the whole report.
    pub max_seconds: f64,
    pub strategy: Option<Budget<'a>>,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            threads: 2,
            max_seconds: 60.,
            strategy: None,
        }
    }
}

#[derive(Debug)]
pub struct Showdown {
    /// Live hands and showdown equity in OOP, IP order.
    pub hands: [usize; 2],
    pub equity: [f64; 2],
}

#[derive(Debug)]
pub struct Root {
    /// Chip values from the start of the child, OOP then IP.
    pub ev: [f64; 2],
    /// OOP frequencies after accounting for both players' blockers.
    pub actions: Vec<(Action, f64)>,
}

#[derive(Debug)]
pub enum Status {
    EquityOnly,
    Masked,
    Cancelled,
    TimeLimit,
    Failed(String),
    /// A fresh solve that missed its target contributes no strategy.
    Unfinished {
        stopped: Stop,
        iterations: u32,
        gap_pct: f64,
    },
    Target {
        iterations: u32,
        gap_pct: f64,
        root: Root,
    },
}

#[derive(Debug)]
pub struct Row {
    pub card: Card,
    /// Probability given the completed line, never renormalized over a mask.
    pub probability: f64,
    pub showdown: Option<Showdown>,
    pub status: Status,
}

#[derive(Debug)]
pub struct Average<T> {
    /// Probability of the included cards. The mean conditions on this subset.
    pub coverage: f64,
    pub mean: T,
}

#[derive(Debug)]
pub struct Report {
    pub parent_stop: Stop,
    pub parent_gap_pct: f64,
    pub pot: f32,
    pub stack: f32,
    /// Every positive-probability card, including cancelled and failed jobs.
    pub rows: Vec<Row>,
    pub equity: Option<Average<[f64; 2]>>,
    /// Only child roots that met their target.
    pub strategy: Option<Average<Root>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub completed: usize,
    pub total: usize,
    pub card: Card,
}

impl Options<'_> {
    fn validate(&self) -> Result<(), String> {
        let time = |s: f64| s > 0. && s <= 3600.;
        if !(1..=64).contains(&self.threads) || !time(self.max_seconds) {
            return Err(
                "expected 1 to 64 workers and a positive report budget up to 3600 seconds".into(),
            );
        }
        if let Some(b) = self.strategy {
            crate::check_memory(b.max_memory_mb)?;
            if !(1..=100_000).contains(&b.max_iterations)
                || !time(b.max_seconds)
                || !b.target_pct.is_finite()
                || b.target_pct < 0.
            {
                return Err("invalid child iteration, time or gap budget".into());
            }
            if let Some(cards) = b.cards
                && (cards.len() > 52 || cards.iter().any(|&c| c >= 52))
            {
                return Err("expected a mask of at most 52 deck cards".into());
            }
        }
        Ok(())
    }
}

/// Run on a background thread. Cards run serially, with at most one active
/// worker pool. Return false from the callback before a card to cancel it
/// and every later card. An in-flight evaluation can overrun the deadline.
/// The total upper bound on showdown evaluations must fit the default
/// [equity::Options] limit. Each strategy solve has its own [Budget].
pub fn runouts(
    parent: &Solved,
    line: &[impl AsRef<str>],
    options: Options<'_>,
    mut proceed: impl FnMut(Progress) -> bool,
) -> Result<Report, String> {
    let start = Instant::now();
    options.validate()?;
    let deal = count::distribution(parent, line, true)?;
    let total = deal.cards.len();
    let mut rows = Vec::with_capacity(total);
    let mut cancelled = false;
    let remaining = || options.max_seconds - start.elapsed().as_secs_f64();
    for (completed, (card, probability)) in deal.cards.into_iter().enumerate() {
        let mut row = Row {
            card,
            probability,
            showdown: None,
            status: Status::TimeLimit,
        };
        if !cancelled && remaining() > 0. {
            cancelled = !proceed(Progress {
                completed,
                total,
                card,
            });
        }
        if cancelled {
            row.status = Status::Cancelled;
        } else if remaining() > 0. {
            row.status =
                evaluate(parent, line, &mut row, options, remaining).unwrap_or_else(Status::Failed);
        }
        rows.push(row);
    }
    let (equity, strategy) = strategy::averages(&rows)?;
    Ok(Report {
        parent_stop: parent.solution().stopped,
        parent_gap_pct: parent.solution().exploitability_pct,
        pot: deal.pot,
        stack: deal.stack,
        rows,
        equity,
        strategy,
    })
}

fn evaluate(
    parent: &Solved,
    line: &[impl AsRef<str>],
    row: &mut Row,
    options: Options<'_>,
    remaining: impl Fn() -> f64,
) -> Result<Status, String> {
    let spot = parent.next_spot(line, row.card)?;
    let result = equity::calculate(
        &spot.board,
        [&spot.oop_range, &spot.ip_range],
        equity::Options {
            threads: options.threads,
            ..Default::default()
        },
    )?;
    row.showdown = Some(Showdown {
        hands: result.players.each_ref().map(|p| p.combos.len()),
        equity: result.players.each_ref().map(|p| p.overall.equity()),
    });
    let Some(mut budget) = options.strategy else {
        return Ok(Status::EquityOnly);
    };
    if budget.cards.is_some_and(|cards| !cards.contains(&row.card)) {
        return Ok(Status::Masked);
    }
    budget.max_seconds = budget.max_seconds.min(remaining());
    if budget.max_seconds <= 0. {
        return Ok(Status::TimeLimit);
    }
    strategy::solve(spot, &result, options.threads, budget)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::Tree;
    use chop_solver::cards::parse_card;

    #[test]
    fn cancellation_keeps_unprocessed_probability() {
        let spot = crate::from_json(
            br#"{
            "board":"Qs9h4d2c","pot":10,"stack":30,
            "oop_range":"AsAd:0.5,8d8h","ip_range":"AsAc,KhKc",
            "turn":{"bet":[],"allin":false},"river":{"bet":[],"allin":false},
            "target_exploitability":1,"max_iterations":2
        }"#,
        )
        .unwrap();
        let parent = Tree::new(spot).unwrap().solve().unwrap();
        let report = runouts(&parent, &["check", "check"], Options::default(), |p| {
            p.completed < 1
        })
        .unwrap();
        assert_eq!(report.rows.len(), 48);
        let ace = report
            .rows
            .iter()
            .find(|r| r.card == parse_card("As").unwrap())
            .unwrap();
        // Only 8d8h vs KhKc survives As, out of 2.5 total pair weight.
        assert_eq!(ace.probability, 1. / (2.5 * 44.));
        assert!(matches!(ace.status, Status::Cancelled));
        assert_eq!(report.equity.unwrap().coverage, 1. / 44.);
        assert!(report.strategy.is_none());
    }
}
