use super::{Index, Key, Plan, Street, Sum, slot};
use std::sync::atomic::{AtomicBool, Ordering};

/// A solve over equivalent runouts. All public lookups still use the original
/// [Plan], including [super::PrizeReport::net] with the caller's scenario index.
#[derive(Debug, PartialEq)]
pub struct Grouped<T> {
    pub stats: GroupStats,
    pub report: T,
}

/// Counts and conservative charges for this grouped solve.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupStats {
    pub scenarios: usize,
    pub groups: usize,
    /// Latest street with an actor anywhere in the tree. None for a terminal root.
    pub last_decision: Option<Street>,
    /// Original node-local information sets and action cells.
    pub rows: usize,
    pub cells: usize,
    /// Additional solve budget including grouping scratch and any prize cache.
    /// Excludes the original plan, borrowed inputs and runtime/allocator overhead.
    pub solve_bytes: usize,
    /// Grouping, all requested sweeps and any prize pricing.
    pub work_units: u128,
}

// The raw index is only for reading the original order and visible keys.
// Never attach an aggregate probability to a representative board.
#[derive(Default)]
pub(super) struct Groups {
    pub stats: GroupStats,
    pub worlds: Vec<(u32, f64)>,
    pub indexes: Vec<Option<Index<Key>>>,
}

impl Groups {
    pub fn build(
        &mut self,
        plan: &Plan,
        check: impl Fn(u128, u128) -> Result<(), String>,
        cancel: &AtomicBool,
    ) -> Result<Option<()>, String> {
        let n = plan.scenarios.len();
        let cancelled = || cancel.load(Ordering::Relaxed);
        let sort = |n: usize| n as u128 * (n.next_power_of_two().ilog2() + 4) as u128;
        let work = plan.nodes.len() as u128 + sort(n);
        let bytes = size_of::<Self>() + size_of::<GroupStats>() + n * size_of::<u32>();
        check(work, bytes as u128)?;

        let mut last = None;
        for id in 0..plan.nodes.len() {
            if cancelled() {
                return Ok(None);
            }
            let node = plan.tree.node(id).unwrap();
            if let Some(actor) = node.actor() {
                last = last.max(Some(slot(node, actor).1));
            }
        }
        let street = last.unwrap_or(Street::Preflop);
        let key = |i: u32| {
            let w = &plan.scenarios[i as usize];
            (w.combos(), w.board(street), plan.order[i as usize])
        };
        let mut ids: Vec<_> = (0..n as u32).collect();
        ids.sort_unstable_by_key(|&i| (key(i), i));
        if cancelled() {
            return Ok(None);
        }
        let chunks = || ids.chunk_by(|&a, &b| key(a) == key(b));
        let count = chunks().count();
        // Every original visible key survives. Sort the groups by first input
        // occurrence, then rebuild only the active indexes at the smaller width.
        let work = work + (1 + plan.stats.indexes as u128) * sort(count);
        let bytes = bytes
            + count * size_of::<(u32, f64)>()
            + size_of_val(&plan.indexes)
            + plan.stats.indexes * Index::<Key>::bytes(count, 0)
            + Index::<Key>::bytes(0, plan.stats.keys);
        check(work, bytes as u128)?;
        self.worlds = Vec::with_capacity(count);
        for chunk in chunks() {
            let mut mass = Sum::default();
            for &i in chunk {
                if cancelled() {
                    return Ok(None);
                }
                mass.add(plan.scenarios[i as usize].probability);
            }
            self.worlds.push((chunk[0], mass.total));
        }
        self.worlds.sort_unstable_by_key(|w| w.0);
        self.indexes = Vec::with_capacity(plan.indexes.len());
        for source in &plan.indexes {
            if cancelled() {
                return Ok(None);
            }
            let Some(source) = source else {
                self.indexes.push(None);
                continue;
            };
            let visible = |i: usize| {
                let raw = self.worlds[i].0 as usize;
                source.starts[source.local[raw] as usize].0
            };
            let Some(index) = Index::new(count, visible, cancel) else {
                return Ok(None);
            };
            debug_assert_eq!(index.starts.len(), source.starts.len());
            self.indexes.push(Some(index));
        }
        self.stats = GroupStats {
            scenarios: n,
            groups: count,
            last_decision: last,
            rows: plan.stats.rows,
            cells: plan.stats.cells,
            work_units: work,
            solve_bytes: bytes,
        };
        Ok(Some(()))
    }
}
