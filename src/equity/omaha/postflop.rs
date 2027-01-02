//! Discounted CFR training and exact profile evaluation for heads-up pot-limit Omaha high.
//!
//! Build a [Betting] and a [deals::Plan] starting on the same street.
//! [Prepared] borrows both. A strategy is a flat slice in [Row::cells] order.
//! Use only the acting hand and visible board in [Row::key] to choose play.
//! The hidden worlds in a row contribute together to a single response.
//! For regular tournament payouts, bind a pot ledger with [Prepared::prizes].

const MAX_BYTES: usize = crate::MAX_SOLVE_MIB << 20;

fn available_bytes(plan: &deals::Plan) -> usize {
    match plan.scope() {
        deals::Scope::Standard => MAX_BYTES,
        deals::Scope::Local => MAX_BYTES.saturating_sub(plan.retained_bytes()),
    }
}

mod index;
mod locks;
pub use locks::Lock;
pub mod navigation;
pub mod sizing;
mod sweep;

pub use crate::postflop::update::{Method, Predictive, Schedule};
pub use sweep::train::{
    PrizeProgress, PrizeSolution, PrizeTrainOptions, Progress, Solution, Stop, TrainEstimate,
    TrainOptions,
};

use super::deals::{self, Group, Key, Seat, Street};
use crate::pot_limit::{Game, Node, Tree};
use chop_solver::cards::Card;
use std::{ops::Range, sync::atomic::AtomicBool};

pub use index::{
    Estimate, Limits, SolveEstimate, estimate, estimate_local_solve, estimate_solve,
    estimate_training,
};
pub use sweep::prizes::{PrizeEstimate, PrizeEvaluator, PrizeHand, PrizeReport, PrizeValue};
pub use sweep::{Hand, Report, Value};

/// Keep the declared start with the tree. The first betting node alone
/// cannot distinguish a skipped flop from a game starting on the turn.
pub struct Betting {
    start: Street,
    tree: Tree,
    locks: Vec<locks::Bound>,
}

impl Betting {
    pub fn new(game: &Game, max_nodes: usize) -> Result<Self, &'static str> {
        Ok(Self {
            start: street(game.start),
            tree: Tree::new(game, max_nodes)?,
            locks: Vec::new(),
        })
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }
}

fn street(s: crate::pot_limit::Street) -> Street {
    use crate::pot_limit::Street as Round;
    match s {
        Round::Flop => Street::Flop,
        Round::Turn => Street::Turn,
        Round::River => Street::River,
    }
}

/// One information set. Rows and cells are numbered by seat (OOP first),
/// then node index, then the key order of [deals::Plan::groups].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub index: usize,
    pub key: Key,
    /// Global half-open strategy span in [Node::choices] order.
    pub cells: Range<usize>,
    /// Indices into the borrowed deal plan, in deal order.
    pub worlds: &'a [u32],
}

#[derive(Default)]
struct Index<'a> {
    groups: Vec<Group<'a>>,
    local: Vec<u32>,
}

#[derive(Clone, Copy, Default)]
struct Offset {
    row: usize,
    cell: usize,
}

#[derive(Clone, Copy)]
struct Branch {
    slot: usize,
    first: Offset,
    width: usize,
}

impl Branch {
    fn at<'a>(self, index: &Index<'a>, i: usize) -> Row<'a> {
        let g = &index.groups[i];
        let first = self.first.cell + self.width * i;
        Row {
            index: self.first.row + i,
            key: g.key,
            cells: first..first + self.width,
            worlds: g.worlds,
        }
    }
}

/// Immutable decision layout. Each active (seat, street) shares a single
/// reverse index across all betting prefixes. Each prefix has its own cells.
pub struct Prepared<'a> {
    betting: &'a Betting,
    deals: &'a deals::Plan,
    nodes: Vec<Option<Branch>>,
    indexes: [Index<'a>; 6],
    split: Offset,
    estimate: Estimate,
}

impl<'a> Prepared<'a> {
    pub fn tree(&self) -> &'a Tree {
        self.betting.tree()
    }

    pub fn deals(&self) -> &'a deals::Plan {
        self.deals
    }

    pub fn stats(&self) -> Estimate {
        self.estimate
    }

    fn branch(&self, node: usize) -> Option<(Branch, &Index<'a>)> {
        let b = self.nodes.get(node).copied().flatten()?;
        Some((b, &self.indexes[b.slot]))
    }

    /// Constant time. Terminals and invalid indices return None.
    pub fn row(&self, node: usize, world: usize) -> Option<Row<'a>> {
        let (b, index) = self.branch(node)?;
        Some(b.at(index, *index.local.get(world)? as usize))
    }

    /// Binary search by a visible key from the same deal plan.
    pub fn find(&self, node: usize, key: Key) -> Option<Row<'a>> {
        let (b, index) = self.branch(node)?;
        let i = index.groups.binary_search_by_key(&key, |g| g.key).ok()?;
        Some(b.at(index, i))
    }

    /// Look up the actor's physical hand with exactly the visible board.
    pub fn lookup(&self, node: usize, hand: [Card; 4], board: &[Card]) -> Option<Row<'a>> {
        let (b, index) = self.branch(node)?;
        let seat = [Seat::Oop, Seat::Ip][b.slot / 3];
        let group = self.deals.lookup(seat, hand, board)?;
        let i = index.local[group.worlds[0] as usize] as usize;
        (index.groups[i].key == group.key).then(|| b.at(index, i))
    }

    /// Enumerate this decision once per visible key, including off-path hands.
    pub fn rows(&self, node: usize) -> Option<impl ExactSizeIterator<Item = Row<'a>>> {
        let (b, index) = self.branch(node)?;
        Some((0..index.groups.len()).map(move |i| b.at(index, i)))
    }

    /// Fixed probabilities for locked hands, uniform play everywhere else.
    pub fn uniform(&self) -> Vec<f64> {
        let mut p = vec![0.; self.estimate.cells];
        for b in self.nodes.iter().flatten() {
            let len = self.indexes[b.slot].groups.len() * b.width;
            p[b.first.cell..][..len].fill(1. / b.width as f64);
        }
        for (row, fixed) in self.locked() {
            p[row.cells].copy_from_slice(fixed);
        }
        p
    }

    /// Evaluate a flat policy for this layout, including off-path rows.
    /// Locked rows must exactly match the values from [Self::uniform].
    /// Best responses must also honor all fixed mixtures.
    /// Each row must sum to one within 1e-12 with all values in [0, 1].
    /// A forced action needs probability one. A reach product that loses
    /// positive support even with internal scaling returns an error.
    /// Returns Ok(None) on cancellation. Payoffs are net ticks from the start.
    pub fn evaluate(&self, policy: &[f64], cancel: &AtomicBool) -> Result<Option<Report>, String> {
        sweep::evaluate(self, policy, cancel)
    }
}

#[test]
fn a_call_must_face_the_whole_betting_range() -> Result<(), String> {
    use crate::pot_limit::{Action, Menu, Round, Street};
    let stop = false.into();
    let deals = deals::exact(
        "2c3d4h9sTc",
        ["AsAh7c8c", "5c6cJdQd:0.75,KsKh7d8d:0.25"],
        Default::default(),
        &stop,
    )?
    .unwrap();
    let game = Game {
        start: Street::River,
        pot: 10,
        stacks: [10; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: Round::default(),
        river: Round {
            open: [
                Menu::default(),
                Menu {
                    all_in: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        },
    };
    let betting = Betting::new(&game, 16)?;
    let layout = Prepared::new(&betting, &deals, Limits::default(), &stop)?.unwrap();
    let ip = layout.tree().root().play(0, Action::Check)?;
    let mut p = layout.uniform();
    for r in layout.rows(ip.index()).unwrap() {
        p[r.cells].copy_from_slice(&[0., 1.]);
    }
    let report = layout.evaluate(&p, &stop)?.unwrap();
    let facing = ip.play(1, Action::Bet(10))?;
    let row = layout.row(facing.index(), 0).unwrap();
    // Calling wins 20 against kings and loses 10 against a straight.
    assert_eq!(
        report.row(row.index).unwrap().action_ev,
        Some([0., -2.5].as_slice())
    );
    assert_eq!(report.seats[0].ev, -1.25);
    assert_eq!(report.seats[0].best_response_ev, 0.);

    // From uniform play, round two folds here. The first half-fold
    // contribution keeps (2/3)^3 of its weight under Stock.
    let options = TrainOptions {
        max_iterations: 2,
        target_pct: None,
        ..Default::default()
    };
    let solved = layout.train(options, &stop, |_| {})?.unwrap();
    assert!((solved.strategy[row.cells.start] - 31. / 35.).abs() < 1e-14);
    assert_eq!(
        solved.report,
        layout.evaluate(&solved.strategy, &stop)?.unwrap()
    );
    Ok(())
}
