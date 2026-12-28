//! Train or evaluate heads-up cash policies on the full deck. A [Tree] supplies preflop
//! actions and the betting menu for marked flops only. Every other flop
//! checks through. Both players must check through the turn and river.
//! The reported responses apply only to this restricted game.

mod solve;
mod sweep;
pub use solve::Report;

use super::{Seat, streets::write_row};
use crate::table::{
    Action, MAX_SIZES,
    deals::marked::{self, Deal, MAX_FLOPS, MAX_HANDS},
    streets::{Node, Street, Tree},
};
use chop_solver::cards::Card;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The public tree includes decisions and terminals, independent of the marks.
pub const MAX_NODES: usize = 128;

/// Combine with [Node::index] to identify one decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// The acting seat's native combo index.
    pub combo: u16,
    /// None before the flop, otherwise three sorted physical cards.
    pub flop: Option<[Card; 3]>,
}

#[derive(Debug, PartialEq)]
pub struct Row {
    pub node: usize,
    pub key: Key,
    /// Frozen frequencies in [Node::choices] order.
    pub strategy: Vec<f64>,
    /// Probability of this player's earlier moves.
    pub own_reach: f64,
    /// Chance and opponent action mass, excluding this player's actions.
    pub counterfactual_reach: f64,
    /// Each action followed by the frozen policy, in net ticks before posts.
    /// Absent when the opponent and chance cannot reach this row.
    pub action_ev: Option<Vec<f64>>,
    /// First maximizing action with optimal continuation, if reachable
    /// against the frozen opponent, even when own reach is zero.
    pub best_response: Option<Action>,
}

impl Row {
    /// Conditional net ticks under the frozen profile.
    pub fn ev(&self) -> Option<f64> {
        Some(
            self.strategy
                .iter()
                .zip(self.action_ev.as_ref()?)
                .map(|(p, v)| p * v)
                .sum(),
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct Evaluation {
    /// Net changes from before posts, in integer chip units (ticks) per deal.
    pub seats: [Seat; 2],
    /// Half the sum of both seats' unilateral gains in ticks per deal.
    pub mean_gain: f64,
    /// One row per decision and supported key, sorted by node then key.
    pub rows: Vec<Row>,
}

/// A reusable public tree, trusted chance counts and terminal settlements.
pub struct Plan<'a> {
    tree: &'a Tree,
    deals: Vec<Deal>,
    // Seat, then street (preflop or flop).
    keys: [[Vec<Key>; 2]; 2],
    // Both net payouts for a seat-zero win, tie or loss.
    payouts: Vec<[[i64; 2]; 3]>,
}

impl<'a> Plan<'a> {
    /// Supply a two-seat [Tree::new] from the blinds with at most [MAX_NODES]
    /// nodes. No turn or river decisions. Only marked flops admit flop actions.
    /// [marked::exact] checks both ranges and all marks and uses 1–16 workers.
    /// The 1–256 MiB budget includes the deal build and one evaluation,
    /// excluding the borrowed tree, caller policy and runtime overhead.
    /// Set cancellation and leave it set to return Ok(None).
    pub fn new(
        tree: &'a Tree,
        ranges: &[&str],
        marks: &[&str],
        threads: usize,
        max_memory_mb: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        if cancel.load(Relaxed) {
            return Ok(None);
        }
        if tree.root().street() != Street::Preflop || tree.root().committed().len() != 2 {
            return Err("Use a heads-up tree from the blinds.".into());
        }
        let n = tree.node_count();
        if n > MAX_NODES || !(1..=256).contains(&max_memory_mb) {
            return Err(format!(
                "Use at most {MAX_NODES} public nodes and 1–256 MiB."
            ));
        }
        if (0..n).any(|i| tree.node(i).unwrap().street() > Street::Flop) {
            return Err("Turn and river betting are unavailable for marked flops.".into());
        }
        // At most 64 keys per decision and seven actions per row. Reserve
        // another MiB for key construction, terminal prices and traversal.
        let workspace = (1 << 20)
            + n * MAX_HANDS
                * MAX_FLOPS
                * (size_of::<Row>() + 2 * (MAX_SIZES + 3) * size_of::<f64>());
        let bytes = (max_memory_mb << 20)
            .checked_sub(workspace)
            .ok_or("Insufficient evaluation budget.")?;
        let Some(deals) = marked::exact(ranges, marks, threads, bytes, cancel)? else {
            return Ok(None);
        };
        let keys = std::array::from_fn(|seat| {
            let mut blind = Vec::new();
            let mut flop = Vec::new();
            for deal in &deals {
                let combo = deal.combos[seat];
                blind.push(Key { combo, flop: None });
                for m in &deal.marked {
                    if m.counts.total() > 0 {
                        flop.push(Key {
                            combo,
                            flop: Some(m.flop),
                        });
                    }
                }
            }
            for keys in [&mut blind, &mut flop] {
                keys.sort_unstable();
                keys.dedup();
            }
            [blind, flop]
        });
        let mut payouts = vec![[[0; 2]; 3]; n];
        for (i, out) in payouts.iter_mut().enumerate() {
            if cancel.load(Relaxed) {
                return Ok(None);
            }
            let node = tree.node(i).unwrap();
            if node.actor().is_none() {
                let net = |ranks: [u8; 2]| node.settle(&ranks).map(|s| [s.net[0], s.net[1]]);
                *out = if node.live_mask().count_ones() == 1 {
                    [net([0, 0])?; 3]
                } else {
                    [net([1, 0])?, net([0, 0])?, net([0, 1])?]
                };
            }
        }
        Ok(Some(Self {
            tree,
            deals,
            keys,
            payouts,
        }))
    }

    fn decisions(&self) -> impl Iterator<Item = (Node<'a>, &[Key])> {
        (0..self.tree.node_count()).filter_map(|i| {
            let node = self.tree.node(i)?;
            let keys = &self.keys[node.actor()?][usize::from(node.street() == Street::Flop)];
            Some((node, keys.as_slice()))
        })
    }

    /// Freeze every supported row once in node then key order, including
    /// off-policy decisions. Return every (action, probability) in choice
    /// order. The same validation as [super::streets::Plan::evaluate] applies.
    /// Reject positive reach products outside normal f64 precision.
    /// Measurement is serial. Cancellation returns Ok(None) without partial rows.
    pub fn evaluate<I>(
        &self,
        cancel: &AtomicBool,
        policy: impl FnMut(Node<'a>, Key) -> I,
    ) -> Result<Option<Evaluation>, String>
    where
        I: IntoIterator<Item = (Action, f64)>,
    {
        if cancel.load(Relaxed) {
            return Ok(None);
        }
        let Some(rows) = self.freeze(cancel, policy)? else {
            return Ok(None);
        };
        self.certify(rows, cancel)
    }

    fn freeze<I>(
        &self,
        cancel: &AtomicBool,
        mut policy: impl FnMut(Node<'a>, Key) -> I,
    ) -> Result<Option<Vec<Row>>, String>
    where
        I: IntoIterator<Item = (Action, f64)>,
    {
        let mut rows = Vec::with_capacity(self.decisions().map(|(_, keys)| keys.len()).sum());
        for (node, keys) in self.decisions() {
            for &key in keys {
                if cancel.load(Relaxed) {
                    return Ok(None);
                }
                let mut strategy = vec![0.; node.choices().len()];
                write_row(&mut strategy, node, rows.len(), policy(node, key))?;
                rows.push(Row {
                    node: node.index(),
                    key,
                    strategy,
                    own_reach: 0.,
                    counterfactual_reach: 0.,
                    action_ev: None,
                    best_response: None,
                });
            }
        }
        Ok(Some(rows))
    }

    fn certify(
        &self,
        mut rows: Vec<Row>,
        cancel: &AtomicBool,
    ) -> Result<Option<Evaluation>, String> {
        let mut seats = [Seat::default(); 2];
        for (seat, result) in seats.iter_mut().enumerate() {
            let measured = self.sweep(seat, &mut rows, None, cancel);
            if cancel.load(Relaxed) {
                return Ok(None);
            }
            *result = measured?;
        }
        Ok(Some(Evaluation {
            mean_gain: (seats[0].gain + seats[1].gain) / 2.,
            seats,
            rows,
        }))
    }
}

#[test]
fn a_preflop_fold_does_not_hide_the_flop_response() -> Result<(), String> {
    use crate::table::{Action::*, Game, Menu, streets::Postflop};
    use chop_solver::{cards::parse_card, equity::combo_index};
    let stop = AtomicBool::new(false);
    let game = Game {
        stacks: vec![8; 2],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let post = Postflop {
        flop: vec![Menu {
            to: vec![2],
            all_in: false,
        }],
        ..Default::default()
    };
    let tree = Tree::new(&game, &post, 32)?;
    let ranges = ["AsAd,KcKd:0.5", "AsQc:0.75,9s9d:0.5"];
    let plan = Plan::new(&tree, &ranges, &["2c7d9h", "As7d6s"], 1, 32, &stop)?.unwrap();
    let aces = combo_index(parse_card("As")?, parse_card("Ad")?) as u16;
    let nines = combo_index(parse_card("9s")?, parse_card("9d")?) as u16;
    let report = plan
        .evaluate(&stop, |node, key| {
            node.choices().map(move |(a, _)| {
                let play = match (node.actor(), key.flop) {
                    (Some(0), None) => a == if key.combo == aces { Fold } else { Call },
                    (Some(0), Some(_)) => matches!(a, Check | Fold),
                    (_, Some(_)) if key.combo == nines => matches!(a, RaiseTo(2) | Fold),
                    _ => matches!(a, Check | Call),
                };
                (a, f64::from(play))
            })
        })?
        .unwrap();
    let check = |a: f64, b: f64| assert!((a - b).abs() < 1e-10);
    check(report.seats[0].ev, 2405177. / 19263420.);
    check(report.seats[0].best_response_ev, 14510141. / 12842280.);
    check(report.seats[1].best_response_ev, -2403881. / 19263420.);
    let facing = tree.replay(&[(0, Call), (1, Check), (1, RaiseTo(2))])?;
    let row = report
        .rows
        .iter()
        .find(|r| r.node == facing.index() && r.key.combo == aces)
        .unwrap();
    assert_eq!(row.own_reach, 0.);
    check(row.counterfactual_reach, 1. / 38916.);
    check(row.action_ev.as_ref().unwrap()[1], -328. / 99.);
    assert_eq!(row.best_response, Some(Fold));

    // Against uniform play, aces complete on the full deck but fold to
    // the bet on this flop. Round one's average weight becomes (2/3)^3.
    let average = plan.solve(2, 1, &stop)?.unwrap().average;
    let call = |node| {
        average
            .rows
            .iter()
            .find(|r| r.node == node && r.key.combo == aces)
            .unwrap()
            .strategy[1]
    };
    check(call(0), 31. / 35.);
    // The first round reaches this decision with half the player's mass.
    check(call(facing.index()), 2. / 31.);
    Ok(())
}
