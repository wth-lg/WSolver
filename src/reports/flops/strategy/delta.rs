//! Compare one action on the same line of two heads-up, no-rake chip models.
//! Open each current or saved local archive separately with [Model::open]. Drop
//! its bytes before opening the other. [compare] can then switch action keys
//! without reloading either model. All differences are right minus left.
//!
//! Join and sort by physical cards. Keep [Row::cards] for focus after sorting.
//! For inspection, use [Row::indices] to look up the original [Model::report]
//! row (status, gap, stop and provisional reach) and [Model::runs] entry
//! (actual method). An absent index means the board was never selected.

use super::{Action, BoardRun, Card, Engine, Report, Spot, Status, Tree, archive};
use chop_solver::spot::Menu;
use std::{collections::BTreeMap, sync::atomic::AtomicBool};

/// A verified single-line projection. The original inputs and one summary per
/// pick survive, with no cached policies, practice hands or solver trees.
#[derive(Debug)]
pub struct Model {
    template: Spot,
    engine: Engine,
    report: Report,
    runs: Vec<BoardRun>,
    paid: [f32; 2],
}

impl Model {
    /// Use the exact original template, ordered picks and engine with the bytes
    /// from [archive::compare_all] or a trusted local checkpoint. The action
    /// prefix must use exact navigation keys. Run off the UI thread. The usual
    /// archive validation scratch applies, one policy at a time, without training.
    /// Requires a successful cache, even for a current report. The retained
    /// template text is capped at 1 MiB and the report at [super::MAX_BOARDS] rows.
    pub fn open(
        template: &Spot,
        boards: &[[Card; 3]],
        engine: Engine,
        bytes: &[u8],
        line: &[&str],
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let mut batch = archive::project(template, boards, engine, bytes, line, cancel)?;
        // The public tree also covers prices when every selected flop is blocked.
        let tree = Tree::new(template.clone())?;
        let mut paid = [0.; 2];
        for (i, key) in line.iter().enumerate() {
            let node = tree.decision(&line[..i])?;
            paid[node.player] = node.choice(key)?.action.amount;
        }
        archive::check_cancel(cancel)?;
        Ok(Self {
            template: template.clone(),
            engine,
            report: batch.reports.remove(0),
            runs: batch.runs,
            paid,
        })
    }

    pub fn template(&self) -> &Spot {
        &self.template
    }

    pub fn engine(&self) -> Engine {
        self.engine
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    pub fn runs(&self) -> &[BoardRun] {
        &self.runs
    }

    /// Additional chips needed to call, zero when a check is legal.
    pub fn price(&self) -> f32 {
        self.paid[1 - self.report.player] - self.paid[self.report.player]
    }
}

fn menus(s: &Spot) -> [Option<&Menu>; 6] {
    [
        s.flop.as_ref(),
        s.flop_ip.as_ref(),
        s.turn.as_ref(),
        s.turn_ip.as_ref(),
        Some(&s.river),
        s.river_ip.as_ref(),
    ]
}

fn same_menu((a, b): (Option<&Menu>, Option<&Menu>)) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return a.is_none() && b.is_none();
    };
    let Menu {
        bet,
        bet_chips,
        raise,
        donk,
        raise_chips,
        raise_x,
        bet_geometric,
        allin,
    } = a;
    *bet == b.bet
        && *bet_chips == b.bet_chips
        && *raise == b.raise
        && *donk == b.donk
        && *raise_chips == b.raise_chips
        && *raise_x == b.raise_x
        && *bet_geometric == b.bet_geometric
        && *allin == b.allin
}

/// Fractions without display rounding. Left is index 0, right is index 1.
/// Only complete, reached rows have frequencies. A measured zero remains Some(0).
#[derive(Debug)]
pub struct Row {
    pub cards: [Card; 3],
    pub indices: [Option<usize>; 2],
    pub frequencies: [Option<f64>; 2],
    /// P(flop) × P(line | flop). Blocked and unreached are known zeros.
    /// Other omissions, including provisional measurements, have no usable mass.
    pub masses: [Option<f64>; 2],
    pub change: Option<f64>,
}

#[derive(Debug)]
pub struct Rates {
    pub left: f64,
    pub right: f64,
    pub change: f64,
}

impl Rates {
    fn new([left, right]: [f64; 2]) -> Self {
        Self {
            left,
            right,
            change: right - left,
        }
    }
}

/// Both averages use exactly the same qualified boards. The decomposition
/// describes a change in frequency. It does not identify a cause or profit.
#[derive(Debug)]
pub struct Summary {
    /// Per-model joint mass on the qualified intersection.
    pub mass: [f64; 2],
    /// Each model normalizes its own reached mass.
    pub reached: Rates,
    /// Each qualified physical flop counts once on each side.
    pub equal: Rates,
    /// Frequency differences at the average of the two normalized weights.
    pub within: f64,
    /// Weight differences at the average of the two frequencies.
    /// Within plus redistribution equals reached.change up to f64 rounding.
    pub redistribution: f64,
}

#[derive(Debug)]
pub struct Comparison {
    pub action: Action,
    /// Union, at most twice [super::MAX_BOARDS]. Initially in card order.
    pub rows: Vec<Row>,
    /// Selected by both, including omissions.
    pub shared: usize,
    /// Complete with positive reached mass on both sides.
    pub qualified: usize,
    /// Absent when qualified is zero.
    pub summary: Option<Summary>,
}

/// Compare an exact action key. Ranges, picks and training settings can
/// differ. Require identical menus (including order and IP overrides) through
/// the river, exact chip sizes, and identical actors and action columns.
pub fn compare(left: &Model, right: &Model, key: &str) -> Result<Comparison, String> {
    let (a, b) = (&left.template, &right.template);
    if left.report.player != right.report.player || left.report.line != right.report.line {
        return Err("Choose the same decision and acting seat.".into());
    }
    if a.pot != b.pot
        || a.stack != b.stack
        || left.paid != right.paid
        || left.report.actions != right.report.actions
    {
        return Err("Pot, stacks, payments or action prices differ.".into());
    }
    if a.raise_cap != b.raise_cap
        || a.allin_threshold != b.allin_threshold
        || !menus(a).into_iter().zip(menus(b)).all(same_menu)
    {
        return Err("Betting rules differ. Check both seats through the river.".into());
    }
    let column = left
        .report
        .actions
        .iter()
        .position(|(k, _)| k == key)
        .ok_or("Unknown action key for this decision.")?;
    let mut joined = BTreeMap::new();
    for (side, model) in [left, right].into_iter().enumerate() {
        for (i, row) in model.report.rows.iter().enumerate() {
            let cards = row.flop.cards;
            let output = joined.entry(cards).or_insert(Row {
                cards,
                indices: [None; 2],
                frequencies: [None; 2],
                masses: [None; 2],
                change: None,
            });
            output.indices[side] = Some(i);
            output.masses[side] = match &row.status {
                Status::Complete(strategy) => {
                    output.frequencies[side] = Some(strategy.frequencies[column]);
                    row.line_probability.map(|p| p * row.flop.probability)
                }
                Status::Blocked | Status::Unreached => Some(0.),
                _ => None,
            };
        }
    }
    let mut rows: Vec<_> = joined.into_values().collect();
    let shared = rows
        .iter()
        .filter(|r| r.indices.iter().all(Option::is_some))
        .count();
    let (qualified, summary) = summarize(&mut rows);
    Ok(Comparison {
        action: left.report.actions[column].1,
        rows,
        shared,
        qualified,
        summary,
    })
}

fn summarize(rows: &mut [Row]) -> (usize, Option<Summary>) {
    let mut mass = [0.; 2];
    let mut qualified = 0;
    for row in rows.iter_mut() {
        if let ([Some(a), Some(b)], [Some(x), Some(y)]) = (row.frequencies, row.masses)
            && x > 0.
            && y > 0.
        {
            row.change = Some(b - a);
            qualified += 1;
            mass[0] += x;
            mass[1] += y;
        }
    }
    if qualified == 0 {
        return (0, None);
    }
    let mut reached = [0.; 2];
    let mut sums = [0.; 2];
    let (mut within, mut redistribution) = (0., 0.);
    for row in rows.iter().filter(|r| r.change.is_some()) {
        let [a, b] = row.frequencies.map(Option::unwrap);
        let [x, y] = row.masses.map(Option::unwrap);
        let (p, q) = (x / mass[0], y / mass[1]);
        reached[0] += p * a;
        reached[1] += q * b;
        sums[0] += a;
        sums[1] += b;
        within += (p + q) * (b - a) * 0.5;
        redistribution += (q - p) * (a + b) * 0.5;
    }
    (
        qualified,
        Some(Summary {
            mass,
            reached: Rates::new(reached),
            equal: Rates::new(sums.map(|s| s / qualified as f64)),
            within,
            redistribution,
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Left,
    Right,
    Change,
    AbsoluteChange,
}

impl Comparison {
    /// Sort raw values. Missing values come last and ties always use ascending cards.
    pub fn sort(&mut self, by: Sort, descending: bool) {
        let value = |row: &Row| match by {
            Sort::Left => row.frequencies[0],
            Sort::Right => row.frequencies[1],
            Sort::Change => row.change,
            Sort::AbsoluteChange => row.change.map(f64::abs),
        };
        self.rows.sort_unstable_by(|a, b| {
            use std::cmp::Ordering::*;
            match (value(a), value(b)) {
                (Some(x), Some(y)) => {
                    if descending {
                        y.total_cmp(&x)
                    } else {
                        x.total_cmp(&y)
                    }
                }
                (Some(_), None) => Less,
                (None, Some(_)) => Greater,
                (None, None) => Equal,
            }
            .then_with(|| a.cards.cmp(&b.cards))
        });
    }
}

#[test]
fn unequal_reach_changes_the_paired_result() {
    let board = |card, masses: [f64; 2], frequencies: [f64; 2]| Row {
        cards: [0, 1, card],
        indices: [Some(0), Some(0)],
        masses: masses.map(Some),
        frequencies: frequencies.map(Some),
        change: None,
    };
    let mut rows = [
        board(2, [0.09, 0.04], [0.2, 0.4]),
        board(3, [0.01, 0.16], [0.8, 0.9]),
    ];
    let (_, summary) = summarize(&mut rows);
    let s = summary.unwrap();
    for (actual, expected) in [
        (s.reached.left, 0.26),
        (s.reached.right, 0.8),
        (s.reached.change, 0.54),
        (s.equal.left, 0.5),
        (s.equal.right, 0.65),
        (s.equal.change, 0.15),
        (s.within, 0.155),
        (s.redistribution, 0.385),
    ] {
        assert!((actual - expected).abs() < 1e-14);
    }
}
