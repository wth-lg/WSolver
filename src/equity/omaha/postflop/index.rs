use super::{
    Betting, Branch, Group, Index, Node, Offset, Prepared, Seat, Street, available_bytes, deals,
};
use crate::pot_limit::Kind;
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_WORK: u64 = 500_000_000;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// One or two workers. Each seat reduces in the same order either way.
    pub threads: usize,
    /// Additional payload for preparation, a policy and one evaluation.
    pub max_bytes: usize,
    /// Limit in [Estimate::work] units for preparation and one evaluation.
    pub max_work: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            threads: 2,
            max_bytes: 256 << 20,
            max_work: 100_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    pub threads: usize,
    /// Distinct seat and street combinations.
    pub indexes: usize,
    /// Shared groups across the active indexes.
    pub keys: usize,
    pub rows: usize,
    pub cells: usize,
    /// Two node-world passes, two scans per active index and one unit per cell.
    pub work: u64,
    /// Prepared layout and array payloads, excluding borrowed inputs.
    pub retained_bytes: usize,
    /// Includes retained bytes, policy, report, scratch and private worker
    /// stacks. Excludes allocator and runtime overhead and the caller's stack.
    pub total_bytes: usize,
    pub(super) depth: [usize; 2],
}

fn slot(node: Node<'_>, actor: usize) -> usize {
    actor * 3 + node.board_len() - 3
}

// Count public nodes and outgoing edges per shared index. Only a genuine
// opponent choice consumes another scratch vector in the responding pass.
fn count(
    node: Node<'_>,
    mut depth: [usize; 2],
    visits: &mut [(u64, u64); 6],
    peak: &mut [usize; 2],
    cancel: &AtomicBool,
) -> Option<()> {
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    if let Kind::Decision(actor) = node.kind() {
        let (nodes, edges) = &mut visits[slot(node, actor)];
        *nodes += 1;
        *edges += node.choices().len() as u64;
        if node.choices().len() > 1 {
            depth[1 - actor] += 1;
            peak[1 - actor] = peak[1 - actor].max(depth[1 - actor]);
        }
        for (_, child) in node.choices() {
            count(child, depth, visits, peak, cancel)?;
        }
    }
    Some(())
}

fn groups(plan: &deals::Plan, slot: usize) -> impl Iterator<Item = Group<'_>> {
    let seat = [Seat::Oop, Seat::Ip][slot / 3];
    let street = [Street::Flop, Street::Turn, Street::River][slot % 3];
    plan.groups(seat, street)
}

struct Layout {
    stats: Estimate,
    counts: [usize; 6],
    split: Offset,
}

/// Count rows and visits without allocating an index, policy or scratch.
pub fn estimate(
    betting: &Betting,
    plan: &deals::Plan,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Estimate>, String> {
    Ok(layout(betting, plan, threads, cancel)?.map(|l| l.stats))
}

/// Array and work budgets for one chip solve, before ranking or indexing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SolveEstimate {
    pub deals: deals::Shape,
    pub layout: Estimate,
    pub training: super::TrainEstimate,
    /// Larger of the deal build bound and the exact retained plan plus
    /// training. Excludes borrowed inputs, allocator and runtime overhead.
    pub total_bytes: usize,
}

/// Project the cost of the actual legal betting tree and ordered boards.
/// The game and deal plan keep all cards compatible with either range.
pub fn estimate_solve(
    betting: &Betting,
    board: &str,
    ranges: [&str; 2],
    threads: usize,
    options: super::TrainOptions<impl Into<super::Method>>,
    order: super::navigation::UpdateOrder,
    cancel: &AtomicBool,
) -> Result<Option<SolveEstimate>, String> {
    let Some(deals) = deals::Scope::Standard.shape(board, ranges, threads, cancel)? else {
        return Ok(None);
    };
    quote(betting, deals, threads, options, order, cancel)
}

/// Price the exact game using [deals::Scope::Local]. The quote includes
/// retained deals alongside training. Compare [SolveEstimate::total_bytes]
/// to the local limit before building a large deal plan.
pub fn estimate_local_solve(
    betting: &Betting,
    board: &str,
    ranges: [&str; 2],
    threads: usize,
    options: super::TrainOptions<impl Into<super::Method>>,
    order: super::navigation::UpdateOrder,
    cancel: &AtomicBool,
) -> Result<Option<SolveEstimate>, String> {
    let Some(deals) = deals::Scope::Local.shape(board, ranges, threads, cancel)? else {
        return Ok(None);
    };
    quote(betting, deals, threads, options, order, cancel)
}

fn quote(
    betting: &Betting,
    deals: deals::Shape,
    threads: usize,
    options: super::TrainOptions<impl Into<super::Method>>,
    order: super::navigation::UpdateOrder,
    cancel: &AtomicBool,
) -> Result<Option<SolveEstimate>, String> {
    let Some(layout) = project(
        betting,
        deals.start,
        deals.worlds,
        threads,
        cancel,
        |slot| Some(deals.groups[slot / 3][slot % 3]),
    )?
    else {
        return Ok(None);
    };
    let training = layout.stats.chip_cost(
        betting.tree().node_count(),
        deals.worlds,
        layout.split.cell,
        options,
        order,
    )?;
    let total_bytes = training
        .total_bytes
        .checked_add(deals.retained_bytes)
        .ok_or("Omaha solve exceeds addressable memory.")?
        .max(deals.estimate.build_bytes);
    Ok(Some(SolveEstimate {
        deals,
        layout: layout.stats,
        training,
        total_bytes,
    }))
}

/// Quote both chip training and the supporting layout without building the
/// index, policy or scratch arrays. The plan itself remains caller-owned.
/// Returns the full horizon cost even when the supplied budgets are lower.
pub fn estimate_training(
    betting: &Betting,
    plan: &deals::Plan,
    threads: usize,
    options: super::TrainOptions<impl Into<super::Method>>,
    order: super::navigation::UpdateOrder,
    cancel: &AtomicBool,
) -> Result<Option<(Estimate, super::TrainEstimate)>, String> {
    let Some(layout) = layout(betting, plan, threads, cancel)? else {
        return Ok(None);
    };
    let fit = layout.stats.chip_cost(
        betting.tree().node_count(),
        plan.worlds().len(),
        layout.split.cell,
        options,
        order,
    )?;
    Ok(Some((layout.stats, fit)))
}

fn layout(
    betting: &Betting,
    plan: &deals::Plan,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Layout>, String> {
    project(
        betting,
        plan.start(),
        plan.worlds().len(),
        threads,
        cancel,
        |slot| {
            let mut total = 0;
            for _ in groups(plan, slot) {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                total += 1;
            }
            Some(total)
        },
    )
}

fn project(
    betting: &Betting,
    start: Street,
    n: usize,
    threads: usize,
    cancel: &AtomicBool,
    group_count: impl Fn(usize) -> Option<usize>,
) -> Result<Option<Layout>, String> {
    if !(1..=2).contains(&threads) {
        return Err("Use one or two workers.".into());
    }
    if betting.start != start {
        return Err("Betting and Omaha deals must start on the same street.".into());
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let tree = betting.tree();
    let mut stats = Estimate {
        threads,
        depth: [1; 2],
        ..Default::default()
    };
    let mut visits = [(0, 0); 6];
    if count(tree.root(), [1; 2], &mut visits, &mut stats.depth, cancel).is_none() {
        return Ok(None);
    }
    // Count edges and worlds before allocating, even for rejected games.
    let mut rows = [0u64; 2];
    let mut cells = [0u64; 2];
    let mut counts = [0; 6];
    for (slot, count) in counts.iter_mut().enumerate() {
        let (nodes, edges) = visits[slot];
        if nodes == 0 {
            continue;
        }
        stats.indexes += 1;
        let Some(visible) = group_count(slot) else {
            return Ok(None);
        };
        *count = visible;
        stats.keys += *count;
        rows[slot / 3] += nodes * *count as u64;
        cells[slot / 3] += edges * *count as u64;
    }
    let overflow = "Omaha profile exceeds addressable memory.";
    stats.rows = usize::try_from(rows[0] + rows[1]).map_err(|_| overflow)?;
    stats.cells = usize::try_from(cells[0] + cells[1]).map_err(|_| overflow)?;
    stats.work = 2 * (tree.node_count() + stats.indexes) as u64 * n as u64 + stats.cells as u64;
    let retained = size_of::<Prepared>() as u64
        + tree.node_count() as u64 * size_of::<Option<Branch>>() as u64
        + stats.keys as u64 * size_of::<Group>() as u64
        + stats.indexes as u64 * n as u64 * size_of::<u32>() as u64;
    stats.retained_bytes = usize::try_from(retained).map_err(|_| overflow)?;
    stats.total_bytes =
        usize::try_from(stats.retained_bytes as u64 + super::sweep::bytes(&stats, n))
            .map_err(|_| overflow)?;
    let split = Offset {
        row: rows[0] as usize,
        cell: cells[0] as usize,
    };
    Ok(Some(Layout {
        stats,
        counts,
        split,
    }))
}

impl<'a> Prepared<'a> {
    /// Check budgets before allocating. Standard deals cap preparation at
    /// 500 million work units. [deals::Scope::Local] uses the supplied work
    /// limit and counts the retained deal plan toward [crate::MAX_SOLVE_MIB].
    /// Cancellation returns Ok(None).
    pub fn new(
        betting: &'a Betting,
        plan: &'a deals::Plan,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        let Some(Layout {
            stats,
            counts,
            split,
        }) = layout(betting, plan, limits.threads, cancel)?
        else {
            return Ok(None);
        };
        let work_limit = match plan.scope() {
            deals::Scope::Standard => limits.max_work.min(MAX_WORK),
            deals::Scope::Local => limits.max_work,
        };
        if stats.work > work_limit {
            return Err(format!(
                "{} work units exceed the Omaha profile budget.",
                stats.work
            ));
        }
        if stats.total_bytes > limits.max_bytes.min(available_bytes(plan)) {
            return Err(format!(
                "Omaha profile needs {} bytes. Reduce ranges or betting choices.",
                stats.total_bytes
            ));
        }
        let mut indexes = std::array::from_fn(|_| Index::default());
        for (slot, len) in counts.into_iter().enumerate() {
            if len == 0 {
                continue;
            }
            let mut index = Index {
                groups: Vec::with_capacity(len),
                local: vec![0; plan.worlds().len()],
            };
            for g in groups(plan, slot) {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                for &w in g.worlds {
                    index.local[w as usize] = index.groups.len() as u32;
                }
                index.groups.push(g);
            }
            indexes[slot] = index;
        }
        let tree = betting.tree();
        let mut offsets = [Offset::default(), split];
        let mut nodes = vec![None; tree.node_count()];
        for (i, entry) in nodes.iter_mut().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let node = tree.node(i).unwrap();
            if let Kind::Decision(actor) = node.kind() {
                let slot = slot(node, actor);
                let width = node.choices().len();
                let next = &mut offsets[actor];
                *entry = Some(Branch {
                    slot,
                    first: *next,
                    width,
                });
                next.row += counts[slot];
                next.cell += counts[slot] * width;
            }
        }
        let prepared = Self {
            betting,
            deals: plan,
            nodes,
            indexes,
            split,
            estimate: stats,
        };
        for lock in &betting.locks {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            if lock.row(&prepared).is_none() {
                return Err(
                    "This locked hand or board is impossible in the supplied ranges.".to_owned(),
                );
            }
        }
        Ok(Some(prepared))
    }
}
