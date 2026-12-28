//! Compact information sets and terminal values for a finite street game.
//! Each betting node owns separate rows. Only the actor's combo and visible
//! board split them. At a best response sum over each row's scenarios before
//! choosing an action. Accumulate a strategy sum once per row.
//!
//! Selected boards condition even preflop play. [Plan::solve] trains only
//! this finite game for chips. [Plan::evaluate] prices a fixed cash policy.
//! [Plan::solve_prizes] uses expected prize changes on a single tournament
//! table. Neither game charges rake.
//! [Plan::solve_grouped] and [Plan::solve_prizes_grouped] can reduce repeated
//! work after the last decision without changing scenario or strategy indices.

mod group;
mod solve;
pub use group::{GroupStats, Grouped};
pub(super) use solve::write_row;
pub use solve::{Evaluation, Hand, PrizeReport, Report};

use super::plan::STACK;
use crate::table::{
    MAX_SEATS,
    deals::streets::{Key, MAX_SCENARIOS, Scenario, Street},
    streets::{Node, Street as Round, Tree},
};
use rayon::prelude::*;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

const SLOTS: usize = MAX_SEATS * 4;
const MAX_WORK: u128 = 500_000_000;

// Compensate for rounding across hidden worlds. A tiny positive regret
// at a tie can turn a uniform policy into a pure one.
#[derive(Clone, Copy, Default)]
pub(super) struct Sum {
    pub(super) total: f64,
    correction: f64,
}

impl Sum {
    pub(super) fn add(&mut self, value: f64) {
        let x = value - self.correction;
        let next = self.total + x;
        self.correction = (next - self.total) - x;
        self.total = next;
    }
}

/// Counts for the accepted inputs. No strategy cells are allocated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Distinct acting seat and street pairs.
    pub indexes: usize,
    /// Unique keys summed over those indexes.
    pub keys: usize,
    /// Number of node-local information sets across the tree.
    pub rows: usize,
    /// Action entries in a flat policy or regret array.
    pub cells: usize,
    pub leaves: usize,
    /// Distinct rank vectors, including folded seats.
    pub orders: usize,
    /// Net chip vectors stored, one per leaf and order.
    pub payoffs: usize,
    /// Plan and retained array payloads excluding borrowed inputs.
    pub retained_bytes: usize,
    /// Conservative payload bound including scratch arrays and requested worker stacks.
    /// Excludes allocator and runtime overhead, borrowed inputs and future trainer buffers.
    pub build_bytes: usize,
}

/// One observable decision row, in node then sorted key order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    /// Global zero-based strategy row.
    pub index: usize,
    pub key: Key,
    /// Global half-open cell span in [Node::choices] order.
    pub cells: Range<usize>,
    /// All compatible scenario indices in original input order.
    pub scenarios: &'a [u32],
}

// One permutation in key order, a reverse lookup and one start per key.
// The scenario index breaks sorting ties but never enters the grouping key.
struct Index<K> {
    members: Vec<u32>,
    local: Vec<u32>,
    starts: Vec<(K, u32)>,
}

impl<K: Ord> Index<K> {
    fn new(n: usize, key: impl Fn(usize) -> K, cancel: &AtomicBool) -> Option<Self> {
        let mut members: Vec<_> = (0..n as u32).collect();
        members.sort_unstable_by_key(|&i| (key(i as usize), i));
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let chunks = || members.chunk_by(|&a, &b| key(a as usize) == key(b as usize));
        let mut starts = Vec::with_capacity(chunks().count());
        let mut local = vec![0; n];
        let mut start = 0;
        for group in chunks() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let id = starts.len() as u32;
            starts.push((key(group[0] as usize), start));
            for &i in group {
                local[i as usize] = id;
            }
            start += group.len() as u32;
        }
        Some(Self {
            members,
            local,
            starts,
        })
    }

    fn bytes(n: usize, distinct: usize) -> usize {
        2 * n * size_of::<u32>() + distinct * size_of::<(K, u32)>()
    }
}

#[derive(Clone, Copy)]
struct Branch {
    slot: usize,
    row: usize,
    cell: usize,
    width: usize,
}

impl Branch {
    fn at(self, index: &Index<Key>, i: usize) -> Row<'_> {
        let (key, start) = index.starts[i];
        let end = index
            .starts
            .get(i + 1)
            .map_or(index.members.len(), |&(_, j)| j as usize);
        let cell = self.cell + i * self.width;
        Row {
            index: self.row + i,
            key,
            cells: cell..cell + self.width,
            scenarios: &index.members[start as usize..end],
        }
    }
}

enum Entry {
    Decision(Branch),
    Leaf(usize),
}

fn slot(node: Node<'_>, actor: usize) -> (usize, Street) {
    let (round, street) = match node.street() {
        Round::Preflop => (0, Street::Preflop),
        Round::Flop => (1, Street::Flop),
        Round::Turn => (2, Street::Turn),
        Round::River => (3, Street::River),
    };
    (actor * 4 + round, street)
}

/// Borrows a betting tree and a complete weighted scenario slice.
/// Lookups allocate nothing. Node IDs are [Node::index] in this tree.
pub struct Plan<'a> {
    tree: &'a Tree,
    scenarios: &'a [Scenario],
    nodes: Vec<Entry>,
    indexes: [Option<Index<Key>>; SLOTS],
    order: Vec<u32>,
    net: Vec<i64>,
    stats: Stats,
}

impl<'a> Plan<'a> {
    pub fn tree(&self) -> &'a Tree {
        self.tree
    }

    pub fn scenarios(&self) -> &'a [Scenario] {
        self.scenarios
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    fn branch(&self, node: usize) -> Option<(Branch, &Index<Key>)> {
        let Entry::Decision(branch) = *self.nodes.get(node)? else {
            return None;
        };
        Some((branch, self.indexes[branch.slot].as_ref()?))
    }

    /// Constant-time lookup. Returns None for a terminal or invalid index.
    pub fn row(&self, node: usize, scenario: usize) -> Option<Row<'_>> {
        let (b, index) = self.branch(node)?;
        Some(b.at(index, *index.local.get(scenario)? as usize))
    }

    /// Binary search by the actor's visible key.
    pub fn find(&self, node: usize, key: Key) -> Option<Row<'_>> {
        let (b, index) = self.branch(node)?;
        let i = index.starts.binary_search_by_key(&key, |&(k, _)| k).ok()?;
        Some(b.at(index, i))
    }

    /// Each row at a decision exactly once, in ascending key order.
    pub fn rows(&self, node: usize) -> Option<impl ExactSizeIterator<Item = Row<'_>>> {
        let (b, index) = self.branch(node)?;
        Some((0..index.starts.len()).map(move |i| b.at(index, i)))
    }

    /// Unweighted net ticks relative to original stacks in seat order.
    /// Returns None for a decision or invalid index.
    pub fn net(&self, node: usize, scenario: usize) -> Option<&[i64]> {
        Some(&self.net[self.payoff(node, scenario)?])
    }

    fn payoff(&self, node: usize, scenario: usize) -> Option<Range<usize>> {
        let Entry::Leaf(base) = *self.nodes.get(node)? else {
            return None;
        };
        let n = self.tree.root().committed().len();
        let start = (base + *self.order.get(scenario)? as usize) * n;
        Some(start..start + n)
    }

    /// Use a complete result of [crate::table::deals::streets::exact].
    /// Probabilities must be positive and total one within 1e-12. The plan
    /// never reweights or drops rows. Use 1–16 workers and 1–256 MiB.
    /// The 500 million work unit cap charges each index for sorting and
    /// scanning scenarios, plus one seat-pair pass per cached settlement.
    /// Cancellation returns Ok(None). Each individual index sort can finish
    /// before observing cancellation.
    pub fn new(
        tree: &'a Tree,
        scenarios: &'a [Scenario],
        threads: usize,
        max_memory_mb: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        if !(1..=16).contains(&threads) || !(1..=256).contains(&max_memory_mb) {
            return Err("Use 1–16 workers and a plan budget of 1–256 MiB.".into());
        }
        let n = scenarios.len();
        if !(1..=MAX_SCENARIOS).contains(&n) {
            return Err(format!("Supply 1–{MAX_SCENARIOS} scenarios."));
        }
        let seats = tree.root().committed().len();
        let cancelled = || cancel.load(Ordering::Relaxed);
        let mut sum = Sum::default();
        for world in scenarios {
            if cancelled() {
                return Ok(None);
            }
            if world.combos().len() != seats || world.ranks().len() != seats {
                return Err("Tree and scenario seat counts differ.".into());
            }
            let p = world.probability;
            if !(p > 0. && p <= 1.) {
                return Err(
                    "Each scenario needs a positive finite probability at most one.".into(),
                );
            }
            sum.add(p);
        }
        if (sum.total - 1f64).abs() > 1e-12 {
            return Err("Scenario probabilities must sum to one.".into());
        }

        let mut active = [None; SLOTS];
        let mut stats = Stats::default();
        for i in 0..tree.node_count() {
            if cancelled() {
                return Ok(None);
            }
            let node = tree.node(i).unwrap();
            if let Some(actor) = node.actor() {
                let (id, street) = slot(node, actor);
                active[id] = Some((actor, street));
            } else {
                stats.leaves += 1;
            }
        }
        stats.indexes = active.iter().flatten().count();
        stats.check(tree, n, threads, max_memory_mb)?;
        let Some(orders) = Index::new(n, |i| scenarios[i].ranks(), cancel) else {
            return Ok(None);
        };
        stats.orders = orders.starts.len();
        stats.check(tree, n, threads, max_memory_mb)?;
        let mut indexes = std::array::from_fn(|_| None);
        for (id, entry) in active.into_iter().enumerate() {
            if let Some((actor, street)) = entry {
                if cancelled() {
                    return Ok(None);
                }
                let Some(index) =
                    Index::new(n, |i| scenarios[i].key(actor, street).unwrap(), cancel)
                else {
                    return Ok(None);
                };
                let keys = index.starts.len();
                stats.keys += keys;
                stats.retained_bytes += Index::<Key>::bytes(n, keys);
                indexes[id] = Some(index);
            }
        }
        let mut nodes = Vec::with_capacity(tree.node_count());
        let mut leaves = Vec::with_capacity(stats.leaves);
        for i in 0..tree.node_count() {
            if cancelled() {
                return Ok(None);
            }
            let node = tree.node(i).unwrap();
            if let Some(actor) = node.actor() {
                let (slot, _) = slot(node, actor);
                let width = node.choices().len();
                let count = indexes[slot].as_ref().unwrap().starts.len();
                nodes.push(Entry::Decision(Branch {
                    slot,
                    row: stats.rows,
                    cell: stats.cells,
                    width,
                }));
                stats.rows = stats.rows.checked_add(count).ok_or("Row count overflow.")?;
                stats.cells = stats
                    .cells
                    .checked_add(count * width)
                    .ok_or("Cell count overflow.")?;
            } else {
                nodes.push(Entry::Leaf(leaves.len() * stats.orders));
                leaves.push(i);
            }
        }
        let Some(net) = price(tree, &leaves, &orders.starts, threads, cancel)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            tree,
            scenarios,
            nodes,
            indexes,
            order: orders.local,
            net,
            stats,
        }))
    }
}

// Two passes: charge the maximum space for every possible key before
// sorting. Charge payouts only after finding the distinct rank orders.
impl Stats {
    fn check(
        &mut self,
        tree: &Tree,
        n: usize,
        threads: usize,
        max_memory_mb: usize,
    ) -> Result<(), String> {
        // At most 2^20 scenarios, 2^18 nodes, 36 indexes and 9 seats.
        // Use wide products until the budget guarantees the arrays fit.
        let seats = tree.root().committed().len();
        let payoffs = self.leaves as u128 * self.orders as u128;
        let sort =
            (self.indexes + 1) as u128 * n as u128 * (n.next_power_of_two().ilog2() + 3) as u128;
        let work = sort + payoffs * (seats * seats) as u128;
        if work > MAX_WORK {
            return Err(format!(
                "{work} work units exceed {MAX_WORK}. Reduce the tree or scenarios."
            ));
        }

        let base = size_of::<Plan>() + tree.node_count() * size_of::<Entry>();
        let scratch = size_of::<[Option<(usize, Street)>; SLOTS]>()
            + size_of::<Vec<usize>>()
            + self.leaves * size_of::<usize>()
            + size_of::<Index<&[u8]>>()
            + Index::<&[u8]>::bytes(n, n);
        let payout_bytes = payoffs * seats as u128 * size_of::<i64>() as u128;
        let bytes = (base + scratch + threads * STACK) as u128
            + self.indexes as u128 * Index::<Key>::bytes(n, n) as u128
            + payout_bytes;
        if bytes > (max_memory_mb as u128) << 20 {
            return Err(format!(
                "Plan estimate of {bytes} bytes exceeds {max_memory_mb} MiB. Reduce workers, tree or scenarios."
            ));
        }
        self.payoffs = payoffs as usize;
        self.build_bytes = bytes as usize;
        // Rank lookup survives pricing. Add each visible index at its actual size.
        self.retained_bytes = base + n * size_of::<u32>() + payout_bytes as usize;
        Ok(())
    }
}

// The cache is leaf-major, then distinct order, then seat. A rank vector
// keeps all places so that a different seat can win each side pot.
fn price(
    tree: &Tree,
    leaves: &[usize],
    orders: &[(&[u8], u32)],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Vec<i64>>, String> {
    let seats = tree.root().committed().len();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let mut net = vec![0; leaves.len() * orders.len() * seats];
    let priced = pool.install(|| {
        net.par_chunks_mut(seats)
            .enumerate()
            .try_for_each(|(i, out)| {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                let node = tree.node(leaves[i / orders.len()]).unwrap();
                let ranks = orders[i % orders.len()].0;
                let result = node
                    .settle(ranks)
                    .expect("validated terminal and seat count");
                out.copy_from_slice(&result.net[..seats]);
                Some(())
            })
    });
    if priced.is_none() || cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }

    Ok(Some(net))
}

#[cfg(test)]
#[test]
fn turn_response_keeps_hidden_rivers_in_one_row() {
    use crate::table::{
        Action::{Call, Check, RaiseTo},
        Game, Menu,
        deals::streets::exact,
        streets::Postflop,
        train::Options,
    };
    let game = Game {
        stacks: vec![10, 10],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let post = Postflop {
        turn: vec![Menu {
            to: vec![],
            all_in: true,
        }],
        ..Default::default()
    };
    let tree = Tree::new(&game, &post, 32).unwrap();
    let cancel = AtomicBool::new(false);
    let rivers = [("2c3d4h7s8s", 1.), ("2c3d4h7sKh", 2.), ("2c3d4h7s8c", 1.)];
    let deals = exact(&["AcAh", "KcKs"], &rivers, 1, &cancel)
        .unwrap()
        .unwrap();
    let plan = Plan::new(&tree, &deals, 1, 8, &cancel).unwrap().unwrap();
    let options = Options {
        max_iterations: 1,
        ..Default::default()
    };
    let report = plan.solve(options, &cancel).unwrap().unwrap();
    let grouped = plan.solve_grouped(options, &cancel).unwrap().unwrap();
    assert_eq!(grouped.stats.groups, 2);
    assert_eq!(grouped.report, report);
    let turn = tree
        .replay(&[(0, Call), (1, Check), (1, RaiseTo(8))])
        .unwrap();
    let row = plan.row(turn.index(), 0).unwrap();
    assert_eq!(row.scenarios, &[0, 1, 2]);
    assert_eq!(row.index, plan.row(turn.index(), 1).unwrap().index);
    let hand = report.row(row.index).unwrap();
    assert_eq!(hand.reach(), 0.25);
    assert_eq!(hand.action_ev.unwrap(), &[-2., 0.]);
    // Against uniform play the button calls a shove for zero, or shoves
    // after a check for one tick. Each line occurs half the time.
    assert_eq!(report.seats[0].best_response_ev, 0.5);
}
