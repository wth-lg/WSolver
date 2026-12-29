//! Summaries of saved physical flops from one heads-up cash exit.
//! Restore one verified snapshot at a time on a worker. No training here.

use super::{Decision, Flop, MAX_BOARDS, Report, Row, Solved, Status, evaluate, summarize};
use crate::{
    navigation::snapshot::comparison_identity,
    reports::flops::{CashFlops, cash_flops},
    table::{Action, heads_up::cash},
};
use chop_solver::cards::parse_board;
use std::sync::atomic::{AtomicBool, Ordering};

/// One chart, common game and one row per saved flop per decision.
/// Rows retain no tree buffers, strategies for individual hands or snapshots.
pub struct Saved {
    line: Vec<(usize, Action)>,
    chance: CashFlops,
    game: Vec<u8>,
    paths: Vec<Decision>,
    rows: Vec<Vec<Row>>,
}

impl Saved {
    /// The complete ordered preflop line determines both ranges and chances.
    pub fn new(
        line: &[(usize, Action)],
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let chance = cash_flops(line, threads, cancel)?.ok_or("Cancelled")?;
        Ok(Self {
            line: line.to_vec(),
            chance,
            game: Vec::new(),
            paths: vec![],
            rows: vec![],
        })
    }

    pub fn chance(&self) -> &CashFlops {
        &self.chance
    }

    /// All opening-street decisions in tree order, once a flop is added.
    pub fn decisions(&self) -> &[Decision] {
        &self.paths
    }

    /// Requires exact range strings from the frozen chart projection. Games
    /// must agree even on later streets. Failed additions leave all rows intact.
    pub fn add(&mut self, solved: &Solved, cancel: &AtomicBool) -> Result<(), String> {
        let tree = solved.tree();
        let spot = tree.spot();
        let board: [u8; 3] = parse_board(&spot.board)?
            .try_into()
            .map_err(|_| "Choose a three-card flop.")?;
        let mut key = board;
        key.sort_unstable();
        if let Some(previous) = self.rows.first() {
            if previous.len() >= MAX_BOARDS {
                return Err(format!("Use at most {MAX_BOARDS} saved boards."));
            }
            if previous.iter().any(|r| r.flop.cards == key) {
                return Err("Duplicate physical flop.".into());
            }
        }
        let flop = self
            .chance
            .catalog
            .boards
            .iter()
            .find(|f| f.cards == key)
            .ok_or("Missing physical flop.")?;
        let deal = cash::flop(&self.line, board, cancel)?.ok_or("Cancelled")?;
        let bayes = deal.probability / (22100. * self.chance.preflop_probability);
        if deal.node != self.chance.node
            || deal.preflop_probability != self.chance.preflop_probability
            || flop.probability <= 0.
            || (flop.probability - bayes).abs() > 1e-10 * flop.probability
            || spot.pot != deal.pot_bb()
            || spot.stack != deal.stack_bb()
            || spot.oop_range != deal.oop.text()
            || spot.ip_range != deal.ip.text()
        {
            return Err("This board or its ranges do not match the selected preflop line.".into());
        }

        // Only the three independently verified fields may vary between boards.
        let mut common = spot.clone();
        common.board.clear();
        common.oop_range.clear();
        common.ip_range.clear();
        let game = comparison_identity(&common, tree)?;
        let first = self.paths.is_empty();
        if !first && self.game != game {
            return Err("Use the same betting tree and settings on every board.".into());
        }
        let paths = if first { tree.decisions() } else { &self.paths };
        let mut rows = Vec::with_capacity(paths.len());
        for path in paths {
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let mut row = Row {
                flop: flop.clone(),
                status: Status::Unreached,
                measurement: None,
                line_probability: None,
            };
            row.status = evaluate(solved, path, &mut row, |_, _| {})?;
            rows.push(row);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        if first {
            self.paths = tree.decisions().to_vec();
            self.game = game;
            self.rows = rows.into_iter().map(|row| vec![row]).collect();
        } else {
            for (column, row) in self.rows.iter_mut().zip(rows) {
                column.push(row)
            }
        }
        Ok(())
    }

    /// Filter saved boards only. For the full filter denominator use the
    /// same predicate on the catalog returned by [Saved::chance].
    pub fn report(&self, index: usize, keep: impl Fn(&Flop) -> bool) -> Option<Report> {
        let path = self.paths.get(index)?;
        let rows = self.rows[index]
            .iter()
            .filter(|r| keep(&r.flop))
            .cloned()
            .collect();
        Some(summarize(rows, path))
    }
}
