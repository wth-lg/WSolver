//! Regular-prize settlements for one Hold’em betting template.
//!
//! The ledger funds a single jointly contestable pot. Only OOP and IP
//! act. The shorter stack behind sets the spot's effective stack and the
//! other player keeps any excess. This prices the compiled actions without
//! adding betting rules, side pots or cards for folded contributors.
//!
//! ```
//! use std::{cmp::Ordering::*, sync::atomic::AtomicBool};
//! use wsolver::{postflop::{Layout, NodeKind}, icm::postflop::{Table, Limits, holdem::*}};
//!
//! let layout = Layout::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?;
//! let table = Table::new(&[35, 40, 20], &[5, 5, 0], &[60., 40.])?;
//! let grid = Grid { ticks_per_bb: 1, odd_tick: OddTick::Oop };
//! let cancel = AtomicBool::new(false);
//! let cache = table.holdem_cache(&layout, grid, Default::default(), Limits::default(), &cancel)?.unwrap();
//! assert!(cache.matches(&table, &layout, grid));
//! let i = layout.nodes().iter().position(|n| matches!(n.kind, NodeKind::Showdown { .. })).unwrap();
//! // Use OOP win, tie and loss masses separately for each seat.
//! let [win, tie, loss] = [Greater, Equal, Less].map(|o| cache.get(i, o).unwrap()[0].change);
//! assert!(win > tie && tie > loss);
//! # Ok::<(), String>(())
//! ```

use super::{
    Cost, Limits, Seat, Table,
    cache::{Key, Prices},
};
use crate::{
    postflop::{Layout, Node, NodeKind},
    river::Rake,
};
use chop_solver::tree::Kind;
use std::{
    cmp::Ordering,
    ptr,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

/// Who gets the extra tick on a split when the starting pot is odd.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OddTick {
    Oop,
    Ip,
}

/// Chip denomination and split rule for the entire layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 1–1000. Finer ticks are below the native action merge tolerance.
    pub ticks_per_bb: u32,
    pub odd_tick: OddTick,
}

impl Grid {
    fn ticks(self, bb: f32) -> Result<u32, String> {
        let scale = f64::from(self.ticks_per_bb);
        let ticks = (f64::from(bb) * scale).round();
        if bb < 0. || !bb.is_finite() || f64::from(bb.next_up() - bb) * scale > 0.125 {
            return Err(format!(
                "Cannot resolve ticks at {bb} bb. Use a coarser grid."
            ));
        }
        if (ticks / scale) as f32 != bb {
            return Err(format!(
                "{bb} bb is off the {} ticks/bb grid. Use exact chip sizes.",
                self.ticks_per_bb
            ));
        }
        Ok(ticks as u32)
    }
}

/// One immutable price table shared across all boards, hands and passes.
#[derive(Debug)]
pub struct Cache<'a> {
    layout: &'a Layout,
    grid: Grid,
    data: Prices<'a>,
}

impl Cache<'_> {
    pub fn cost(&self) -> Cost {
        self.data.cost
    }

    /// Check both source identities and the denomination and split rule once
    /// before interpreting node indices from a caller.
    pub fn matches(&self, table: &Table, layout: &Layout, grid: Grid) -> bool {
        ptr::eq(self.data.table, table) && ptr::eq(self.layout, layout) && self.grid == grid
    }

    /// Constant-time lookup by [Layout::nodes] index. Greater means OOP wins.
    /// Folds ignore strength. Returns all seats in ledger order, or None for a
    /// decision, chance node or unknown index.
    pub fn get(&self, index: usize, oop_vs_ip: Ordering) -> Option<&[Seat]> {
        self.data.get(index, oop_vs_ip)
    }
}

impl Table {
    /// Build once for an unraked layout. Pass the intended cash rake setting
    /// explicitly so an enabled fee cannot silently disappear.
    ///
    /// Pot, stack, street action totals and cumulative commitments must be
    /// the nearest f32 encodings of whole ticks, with f32 spacing at most
    /// 1/8 tick. Even percentage menus can fail this check. Supply fixed
    /// on-grid amounts instead. [Limits] cover extra storage and work only.
    /// Cancellation returns Ok(None). An in-progress sort can complete.
    pub fn holdem_cache<'a>(
        &'a self,
        layout: &'a Layout,
        grid: Grid,
        rake: Rake,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Option<Cache<'a>>, String> {
        if rake.enabled() {
            return Err("Disable cash rake for tournament prizes.".into());
        }
        if !(1..=1000).contains(&grid.ticks_per_bb) {
            return Err("Supply 1–1000 ticks per big blind.".into());
        }
        let spot = layout.tree().spot();
        let cap = self.behind[0].min(self.behind[1]);
        if grid.ticks(spot.pot)? != self.pot || grid.ticks(spot.stack)? != cap {
            return Err(
                "Match the funded pot and the smaller active stack behind to the spot.".into(),
            );
        }
        if cancel.load(Relaxed) {
            return Ok(None);
        }
        let nodes = layout.nodes();
        if nodes.len() > crate::table::MAX_NODES || 2 * nodes.len() as u64 > limits.max_work {
            return Err(
                "Prize cache exceeds the template scan budget. Reduce betting choices.".into(),
            );
        }
        let settlements = nodes
            .iter()
            .map(|node| match node.kind {
                NodeKind::Fold { .. } => 1,
                NodeKind::Showdown { .. } => 3,
                _ => 0,
            })
            .sum();
        let walk = Walk {
            nodes,
            grid,
            pot: self.pot.into(),
            cap,
            cancel,
        };
        let data = self.prices(
            nodes.len(),
            settlements,
            size_of::<Cache>(),
            limits,
            cancel,
            |keys| walk.visit(0, 0, [0; 2], keys),
        )?;
        Ok(data.map(|data| Cache { layout, grid, data }))
    }
}

struct Walk<'a> {
    nodes: &'a [Node],
    grid: Grid,
    pot: i64,
    cap: u32,
    cancel: &'a AtomicBool,
}

impl Walk<'_> {
    // Both players paid the same amount on completed streets. A raise-to
    // replaces the actor's current street total, including on a re-raise.
    fn visit(
        &self,
        i: usize,
        paid: u32,
        street: [u32; 2],
        keys: &mut Vec<Key>,
    ) -> Result<bool, String> {
        use Ordering::*;
        if self.cancel.load(Relaxed) {
            return Ok(false);
        }
        match &self.nodes[i].kind {
            NodeKind::Decision {
                player: p, actions, ..
            } => {
                let own = street[*p];
                let other = street[1 - p];
                let left = self.cap - paid;
                for branch in actions {
                    let amount = self.grid.ticks(branch.action.amount)?;
                    let valid = match branch.action.kind {
                        Kind::Check => amount == own && own == other,
                        Kind::Fold => amount == own && own < other,
                        Kind::Call => amount == other && own < other,
                        Kind::Bet | Kind::Raise => amount > other && amount < left,
                        Kind::AllIn => amount > other && amount == left,
                    };
                    if !valid {
                        return Err(format!(
                            "Action at node {i} conflicts with the tick commitments."
                        ));
                    }
                    let mut next = street;
                    next[*p] = amount;
                    if !self.visit(branch.child, paid, next, keys)? {
                        return Ok(false);
                    }
                }
            }
            NodeKind::Chance { child, .. } => {
                if street[0] != street[1] {
                    return Err("Unmatched commitments at the end of a street.".into());
                }
                return self.visit(*child, paid + street[0], [0; 2], keys);
            }
            NodeKind::Fold { total, .. } | NodeKind::Showdown { total } => {
                let [a, b] = [self.grid.ticks(total[0])?, self.grid.ticks(total[1])?];
                if [a, b] != street.map(|v| paid + v) {
                    return Err(format!(
                        "Terminal {i} disagrees with the action totals in ticks."
                    ));
                }
                // Return the unmatched part to the bettor. Only matched
                // contributions change the winner's net from the spot.
                let matched = i64::from(a.min(b));
                let win = self.pot + matched;
                let loss = -matched;
                let index = i as u32;
                if let NodeKind::Fold { folder, .. } = self.nodes[i].kind {
                    keys.push((if folder == 0 { loss } else { win }, index, None));
                } else {
                    let tie = match self.grid.odd_tick {
                        OddTick::Oop => (self.pot + 1) / 2,
                        OddTick::Ip => self.pot / 2,
                    };
                    keys.push((loss, index, Some(Less)));
                    keys.push((tie, index, Some(Equal)));
                    keys.push((win, index, Some(Greater)));
                }
            }
        }
        Ok(true)
    }
}
