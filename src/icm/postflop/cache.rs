use super::{Seat, Table};
use crate::pot_limit::{Kind, Tree};
use std::{
    cmp::Ordering,
    ptr,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

/// Construction limits. Defaults are also hard ceilings.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Additional logical storage, up to 64 MiB.
    pub max_bytes: usize,
    /// Up to 100 million [Cost::work] units.
    pub max_work: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 64 << 20,
            max_work: 100_000_000,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cost {
    /// One settlement per fold and three per showdown.
    pub settlements: usize,
    /// Distinct chip vectors priced, excluding the pre-hand baseline.
    pub distinct: usize,
    /// Two tree scans, a sort and grouping charge of ceil(log2(settlements)) + 2
    /// per settlement, and seats × 2^seats per distinct vector.
    pub work: u64,
    /// Cache and array payloads. Excludes borrowed tree and table.
    pub retained_bytes: usize,
    /// Includes temporary sort keys and 16 KiB for a single ICM evaluation.
    /// Excludes allocator overhead and caller stack.
    pub total_bytes: usize,
}

/// Immutable terminal prices for a specific table and pot-limit tree.
#[derive(Debug)]
pub struct Cache<'a> {
    tree: &'a Tree,
    data: Prices<'a>,
}

// OOP net ticks identify both stacks. None denotes a fold.
pub(super) type Key = (i64, u32, Option<Ordering>);

#[derive(Debug)]
pub(super) struct Prices<'a> {
    pub table: &'a Table,
    pub cost: Cost,
    offsets: Vec<[u32; 3]>,
    prices: Vec<Seat>,
}

impl Cache<'_> {
    // Move the existing arrays into a replay that owns this exact tree.
    // Each offset points to OOP followed by IP and any idle seats.
    pub(crate) fn into_parts(self) -> (Vec<[u32; 3]>, Vec<Seat>) {
        (self.data.offsets, self.data.prices)
    }

    pub fn cost(&self) -> Cost {
        self.data.cost
    }

    /// Check identity once before using indices from a prepared game.
    pub fn matches(&self, table: &Table, tree: &Tree) -> bool {
        ptr::eq(self.data.table, table) && ptr::eq(self.tree, tree)
    }

    /// Constant-time lookup in the bound tree by node index and OOP's
    /// strength relative to IP. Folds ignore strength. Decisions and unknown
    /// indices return None.
    pub fn get(&self, index: usize, oop_vs_ip: Ordering) -> Option<&[Seat]> {
        self.data.get(index, oop_vs_ip)
    }
}

impl Prices<'_> {
    pub fn get(&self, index: usize, oop_vs_ip: Ordering) -> Option<&[Seat]> {
        let offset = self.offsets.get(index)?[slot(oop_vs_ip)];
        if offset == u32::MAX {
            return None;
        }
        let start = offset as usize;
        Some(&self.prices[start..start + self.table.behind.len()])
    }
}

fn slot(order: Ordering) -> usize {
    (order as i8 + 1) as usize
}

fn outcomes(kind: Kind) -> &'static [Option<Ordering>] {
    use Ordering::*;
    match kind {
        Kind::Decision(_) => &[],
        Kind::Fold { .. } => &[None],
        Kind::Showdown => &[Some(Less), Some(Equal), Some(Greater)],
    }
}

impl Table {
    /// Price each distinct settlement once, before traversal. Checks the
    /// ledger against the root and budgets the sort before allocating keys,
    /// then checks the distinct count before allocating prices or running ICM.
    /// Cancellation returns Ok(None). An in-progress sort can complete.
    pub fn cache<'a>(
        &'a self,
        tree: &'a Tree,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Option<Cache<'a>>, String> {
        if tree.root().pot() != self.pot || tree.root().behind() != self.behind[..2] {
            return Err(
                "Match the starting pot and both stacks behind to the tournament ledger.".into(),
            );
        }
        let stopped = || cancel.load(Relaxed);
        if stopped() {
            return Ok(None);
        }

        let nodes = tree.node_count();
        let settlements: usize = (0..nodes)
            .map(|i| outcomes(tree.node(i).unwrap().kind()).len())
            .sum();
        let data = self.prices(
            nodes,
            settlements,
            size_of::<Cache>(),
            limits,
            cancel,
            |keys| {
                for i in 0..nodes {
                    if stopped() {
                        return Ok(false);
                    }
                    let node = tree.node(i).unwrap();
                    for &order in outcomes(node.kind()) {
                        let net = node.net(order.unwrap_or(Ordering::Equal))?;
                        keys.push((net[0], i as u32, order));
                    }
                }
                Ok(true)
            },
        )?;
        Ok(data.map(|data| Cache { tree, data }))
    }

    pub(super) fn prices(
        &self,
        nodes: usize,
        settlements: usize,
        cache_bytes: usize,
        limits: Limits,
        cancel: &AtomicBool,
        collect: impl FnOnce(&mut Vec<Key>) -> Result<bool, String>,
    ) -> Result<Option<Prices<'_>>, String> {
        let n = self.behind.len();
        let stopped = || cancel.load(Relaxed);
        if stopped() {
            return Ok(None);
        }
        // Both adapters allow at most 2^18 nodes and each has at most three outcomes.
        // Even ten seats per outcome fit in a u32 offset and 32-bit byte count.
        let budget = |distinct: usize| -> Result<Cost, String> {
            let work = 2 * nodes as u64
                + settlements as u64 * (u64::from(settlements.next_power_of_two().ilog2()) + 2)
                + (distinct * n) as u64 * (1 << n);
            let retained_bytes =
                cache_bytes + nodes * size_of::<[u32; 3]>() + distinct * n * size_of::<Seat>();
            let total_bytes = retained_bytes + settlements * size_of::<Key>() + (16 << 10);
            if work > limits.max_work.min(Limits::default().max_work) {
                return Err(format!(
                    "Prize cache needs at least {work} work units. Reduce betting choices."
                ));
            }
            if total_bytes > limits.max_bytes.min(Limits::default().max_bytes) {
                return Err(format!(
                    "Prize cache needs at least {total_bytes} bytes. Reduce betting choices."
                ));
            }
            Ok(Cost {
                settlements,
                distinct,
                work,
                retained_bytes,
                total_bytes,
            })
        };
        budget(1)?;
        let mut keys = Vec::<Key>::with_capacity(settlements);
        if !collect(&mut keys)? || stopped() {
            return Ok(None);
        }
        debug_assert_eq!(keys.len(), settlements);
        // The net pair sums to the fixed pot. OOP's ticks identify both stacks.
        keys.sort_unstable_by_key(|k| k.0);
        if stopped() {
            return Ok(None);
        }
        let groups = || keys.chunk_by(|a, b| a.0 == b.0);
        let cost = budget(groups().count())?;
        let mut offsets = vec![[u32::MAX; 3]; nodes];
        let mut prices = Vec::with_capacity(cost.distinct * n);
        for group in groups() {
            if stopped() {
                return Ok(None);
            }
            let start = prices.len() as u32;
            let oop = group[0].0;
            prices.extend(self.price([oop, i64::from(self.pot) - oop])?);
            for &(_, index, order) in group {
                let row = &mut offsets[index as usize];
                match order {
                    None => *row = [start; 3],
                    Some(o) => row[slot(o)] = start,
                }
            }
        }
        Ok((!stopped()).then_some(Prices {
            table: self,
            cost,
            offsets,
            prices,
        }))
    }
}
