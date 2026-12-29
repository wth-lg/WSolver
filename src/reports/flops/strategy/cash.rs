//! Summaries of saved physical flops from one heads-up cash exit.
//! Restore one verified snapshot at a time on a worker. No training here.

use super::{Decision, Flop, MAX_BOARDS, Report, Row, Solved, Status, evaluate, summarize};
use crate::{
    navigation::snapshot::comparison_identity,
    reports::flops::{CashFlops, Catalog, calculate, cash_flops},
    table::{Action, heads_up::cash},
};
use chop_solver::{cards::parse_board, range::parse_range};
use std::sync::atomic::{AtomicBool, Ordering};

enum Source {
    Chart {
        line: Vec<(usize, Action)>,
        chance: CashFlops,
    },
    Ranges {
        ranges: [String; 2],
        pot: f32,
        stack: f32,
        catalog: Catalog,
    },
}

/// One pair of ranges, common game and one row per saved flop per decision.
/// Rows retain no tree buffers, strategies for individual hands or snapshots.
pub struct Saved {
    source: Source,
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
            source: Source::Chart {
                line: line.to_vec(),
                chance,
            },
            game: Vec::new(),
            paths: vec![],
            rows: vec![],
        })
    }

    /// Explicit private-hand assumptions before any public card removal.
    /// Includes only the two players reaching this flop. The pot includes
    /// dead money. No preflop prior or folded hand distribution is inferred.
    pub fn with_ranges(
        ranges: [&str; 2],
        pot: f32,
        stack: f32,
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        if [pot, stack].iter().any(|&v| !v.is_finite() || v <= 0.) {
            return Err("Use a positive starting pot and stack.".into());
        }
        let catalog = calculate(ranges, threads, cancel)?.ok_or("Cancelled")?;
        Ok(Self {
            source: Source::Ranges {
                ranges: ranges.map(str::to_owned),
                pot,
                stack,
                catalog,
            },
            game: Vec::new(),
            paths: Vec::new(),
            rows: Vec::new(),
        })
    }

    /// A chart exit exists only for a measured preflop policy.
    pub fn chart(&self) -> Option<&CashFlops> {
        match &self.source {
            Source::Chart { chance, .. } => Some(chance),
            Source::Ranges { .. } => None,
        }
    }

    pub fn catalog(&self) -> &Catalog {
        match &self.source {
            Source::Chart { chance, .. } => &chance.catalog,
            Source::Ranges { catalog, .. } => catalog,
        }
    }

    /// All opening-street decisions in tree order, once a flop is added.
    pub fn decisions(&self) -> &[Decision] {
        &self.paths
    }

    /// Checks the original chart strings or exact assumed combo weights. Games
    /// must agree even on later streets. Failed additions leave all rows intact.
    pub fn add(&mut self, solved: &Solved, cancel: &AtomicBool) -> Result<(), String> {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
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
            .catalog()
            .boards
            .iter()
            .find(|f| f.cards == key)
            .ok_or("Missing physical flop.")?;
        let matches = match &self.source {
            Source::Chart { line, chance } => {
                let deal = cash::flop(line, board, cancel)?.ok_or("Cancelled")?;
                let bayes = deal.probability / (22100. * chance.preflop_probability);
                deal.node == chance.node
                    && deal.preflop_probability == chance.preflop_probability
                    && (flop.probability - bayes).abs() <= 1e-10 * flop.probability
                    && spot.pot == deal.pot_bb()
                    && spot.stack == deal.stack_bb()
                    && spot.oop_range == deal.oop.text()
                    && spot.ip_range == deal.ip.text()
            }
            Source::Ranges {
                ranges, pot, stack, ..
            } => {
                spot.pot == *pot
                    && spot.stack == *stack
                    && parse_range(&ranges[0], &board)? == parse_range(&spot.oop_range, &board)?
                    && parse_range(&ranges[1], &board)? == parse_range(&spot.ip_range, &board)?
            }
        };
        if !matches || flop.probability <= 0. {
            return Err("This board, price or hand range does not match the selected game.".into());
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
    /// same predicate on the catalog returned by [Saved::catalog].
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
