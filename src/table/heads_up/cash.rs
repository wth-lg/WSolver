//! Physical flop ranges from the built-in HU20 v1 checkdown chart.
//! The button is seat 0. The big blind is seat 1 and acts first on the flop.

use super::{CLASSES, Flop, MAX_NODES, Policy, Prepared, Reach};
use crate::{
    navigation::snapshot::checksum,
    table::{
        Action::{self, Call, Check, Fold, RaiseTo},
        Game, Menu, Tree,
    },
};
use chop_solver::cards::Card;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::sync::atomic::{AtomicBool, Ordering};

/// All non-all-in exits, in (seat, action) order. Raise targets are total ticks,
/// including blinds, at two ticks per bb. Equal pots can have different ranges.
pub const LINES: [&[(usize, Action)]; 5] = [
    &[(0, Call), (1, Check)],
    &[(0, RaiseTo(5)), (1, Call)],
    &[(0, Call), (1, RaiseTo(5)), (0, Call)],
    &[(0, RaiseTo(5)), (1, RaiseTo(15)), (0, Call)],
    &[(0, Call), (1, RaiseTo(5)), (0, RaiseTo(15)), (1, Call)],
];

/// Condition the frozen 20 bb average on a complete line and three distinct
/// physical cards, preserving board order. No training or postflop evaluation.
/// Run on a worker. Cancellation returns `Ok(None)` and first-use matchup
/// expansion can finish before cancellation is observed, as in [Prepared::new].
///
/// ```
/// use chop_solver::cards::parse_board;
/// use std::sync::atomic::AtomicBool;
/// use wsolver::table::{Action::{Call, RaiseTo}, heads_up::cash};
///
/// let line = [(0, Call), (1, RaiseTo(5)), (0, Call)];
/// let board = parse_board("Qc 8h 3s").unwrap().try_into().unwrap();
/// let f = cash::flop(&line, board, &AtomicBool::new(false)).unwrap().unwrap();
/// assert_eq!((f.node, f.pot_bb(), f.stack_bb()), (15, 5., 17.5));
/// ```
pub fn flop(
    line: &[(usize, Action)],
    board: [Card; 3],
    cancel: &AtomicBool,
) -> Result<Option<Flop>, &'static str> {
    with_chart(line, cancel, |_, prepared, policy| {
        prepared.flop(policy, line, board, cancel)
    })
}

/// Seat likelihoods before conditioning on any public cards.
pub(crate) fn reach(
    line: &[(usize, Action)],
    cancel: &AtomicBool,
) -> Result<Option<Reach>, &'static str> {
    with_chart(line, cancel, |tree, prepared, policy| {
        let mut node = tree.root();
        for &(seat, action) in line {
            node = node.play(seat, action)?;
        }
        prepared.reach(policy, node.index(), cancel)
    })
}

fn with_chart<T>(
    line: &[(usize, Action)],
    cancel: &AtomicBool,
    read: impl FnOnce(&Tree, &mut Prepared<'_>, &Policy<'_>) -> Result<Option<T>, &'static str>,
) -> Result<Option<T>, &'static str> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if !LINES.contains(&line) {
        return Err("expected a complete HU20 line with both players still holding chips");
    }
    let (tree, rows) = chart()?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .map_err(|_| "could not start the HU20 flop worker")?;
    let Some(mut prepared) = Prepared::new(&tree, &pool, cancel)? else {
        return Ok(None);
    };
    let policy = prepared.policy(|node| &rows[node.index()])?;
    read(&tree, &mut prepared, &policy)
}

#[derive(Deserialize)]
struct Chart<'a> {
    id: &'a str,
    version: u32,
    class_order: &'a str,
    seats: [&'a str; 2],
    #[serde(borrow)]
    pages: Vec<Page<'a>>,
}

#[derive(Deserialize)]
struct Page<'a> {
    node: usize,
    actor: usize,
    paid_ticks: [u32; 2],
    choices: Vec<(&'a str, usize)>,
    #[serde(borrow)]
    classes: Vec<Class<'a>>,
}

#[derive(Deserialize)]
struct Class<'a> {
    #[serde(borrow)]
    policy: Vec<&'a RawValue>,
}

fn chart() -> Result<(Tree, Vec<Vec<f64>>), &'static str> {
    // Pin the entire built-in artifact, including class order, rules and all
    // policy decimals. The checksum detects accidental asset changes.
    let bytes = include_bytes!("../../../assets/cash/hu20-v1/hu20.json");
    if checksum(bytes) != 0xcdb6_c52d_3d1f_5913 {
        return Err("the built-in HU20 chart changed");
    }
    let chart: Chart = serde_json::from_slice(bytes).map_err(|_| "invalid HU20 chart")?;
    if chart.id != "hu20"
        || chart.version != 1
        || chart.class_order != "heads_up::class_index"
        || chart.seats != ["BTN", "BB"]
    {
        return Err("unexpected HU20 chart format");
    }
    let game = Game {
        stacks: vec![40, 40],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: [vec![5], vec![15], vec![]]
            .map(|to| Menu { to, all_in: true })
            .into(),
    };
    let tree = Tree::new(&game, MAX_NODES)?;
    let mut rows = vec![Vec::new(); tree.node_count()];
    let mut pages = chart.pages.into_iter();
    for (i, matrix) in rows.iter_mut().enumerate() {
        let node = tree.node(i).unwrap();
        let Some(actor) = node.actor() else { continue };
        let page = pages.next().ok_or("missing HU20 decision")?;
        if page.node != i
            || page.actor != actor
            || page.paid_ticks != node.bets()
            || page.choices.len() != node.choices().len()
        {
            return Err("HU20 decision does not match the betting tree");
        }
        for ((label, index), (action, child)) in page.choices.iter().zip(node.choices()) {
            let matches = match action {
                Fold => *label == "fold",
                Check => *label == "check",
                Call => *label == "call",
                RaiseTo(to) => *label == format!("raise_to_ticks:{to}"),
            };
            if !matches || *index != child.index() {
                return Err("HU20 action does not match the betting tree");
            }
        }
        let width = page.choices.len();
        if page.classes.len() != CLASSES {
            return Err("missing or extra HU20 hand classes");
        }
        matrix.reserve(CLASSES * width);
        // Display prices can be absent. Every class still has a raw policy.
        for class in page.classes {
            if class.policy.len() != width {
                return Err("wrong number of HU20 actions for a hand class");
            }
            for p in class.policy {
                matrix.push(p.get().parse().map_err(|_| "invalid HU20 probability")?);
            }
        }
    }
    if pages.next().is_some() {
        return Err("extra HU20 decision");
    }
    Ok((tree, rows))
}
