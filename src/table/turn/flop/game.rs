use super::*;
use crate::table::{
    deals::bunching::RiverIndex,
    streets::{Sizes, Street, Tree},
    turn::{
        Chips, Hand, Plan,
        plan::{Choice, Layout},
    },
};
use std::{ops::Range, sync::Arc};

pub(super) struct Next {
    pub plan: Arc<Plan>,
    pub span: Range<usize>,
}

/// A fixed three-street game. There is one opening strategy. Every
/// later decision has separate rows for the visible public cards.
pub struct Game {
    pub(super) board: [Card; 3],
    pub(super) layout: Budget,
    pub(super) rows: Vec<Option<Choice>>,
    pub(super) turns: Distribution<Next>,
}

impl Deal {
    /// Check the full numerical payload before constructing any river
    /// matrices. Seat numbers in the menus are in betting order.
    pub fn build(
        &self,
        chips: Chips,
        sizes: &Sizes,
        turns: &[Card],
        bytes: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Game>, &'static str> {
        self.assemble(chips, sizes, turns, (bytes, false), pool, stop)
    }

    /// Accept a game whose compact training arrays fit the budget.
    pub fn build_compact(
        &self,
        chips: Chips,
        sizes: &Sizes,
        turns: &[Card],
        bytes: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Game>, &'static str> {
        self.assemble(chips, sizes, turns, (bytes, true), pool, stop)
    }

    fn assemble(
        &self,
        chips: Chips,
        sizes: &Sizes,
        turns: &[Card],
        (bytes, compact): (usize, bool),
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Game>, &'static str> {
        let Some(layout) = self.budget(chips, sizes, turns, pool, stop)? else {
            return Ok(None);
        };
        if layout.required(compact) > bytes {
            return Err("Choose fewer bets or turn cards, or raise the flop memory limit.");
        }
        self.expand(chips, sizes, turns, layout, pool, stop)
    }

    pub(super) fn expand(
        &self,
        chips: Chips,
        sizes: &Sizes,
        turns: &[Card],
        layout: Budget,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Game>, &'static str> {
        let mut end = layout.opening;
        let mut remaining = layout.matrices;
        let index = if layout.indexed {
            let Some(index) = RiverIndex::build(remaining, pool, stop)? else {
                return Ok(None);
            };
            remaining -= RiverIndex::BYTES;
            Some(index)
        } else {
            None
        };
        let Some(turns) = self.collect_turns(turns, pool, stop, |q| {
            let branch = Layout::starting(&q, chips, sizes, Street::Flop)?;
            let bytes = if layout.indexed {
                q.index_bytes()
            } else {
                q.matrix_bytes()
            };
            remaining = remaining
                .checked_sub(bytes)
                .ok_or("Unexpected card budget.")?;
            let Some(r) = q.run(pool, stop, index.as_ref())? else {
                return Ok(None);
            };
            let p = branch.finish(Arc::new(r))?;

            let start = end;
            end += p.cells();
            Ok(Some(Next {
                plan: Arc::new(p),
                span: start..end,
            }))
        })?
        else {
            return Ok(None);
        };
        if end != layout.cells || remaining != 0 {
            return Err("The card distribution changed during setup.");
        }
        let source = &turns.branches[0].data.plan;
        let mut offset = 0;
        let rows = source
            .rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                if source.tree().node(i)?.street() != Street::Flop {
                    return None;
                }
                let r = row.as_ref()?;
                let start = offset;
                offset += layout.hands[r.side] * r.children.len();
                Some(Choice {
                    cells: start..offset,
                    ..r.clone()
                })
            })
            .collect();
        if offset != layout.opening {
            return Err("The flop rows changed during setup.");
        }
        Ok(Some(Game {
            board: self.flop,
            layout,
            rows,
            turns,
        }))
    }
}

impl Game {
    pub fn board(&self) -> [Card; 3] {
        self.board
    }
    pub fn budget(&self) -> Budget {
        self.layout
    }
    pub fn tree(&self) -> &Tree {
        self.turns.branches[0].data.plan.tree()
    }
    pub fn chips(&self) -> Chips {
        self.turns.branches[0].data.plan.chips()
    }
    pub fn hands(&self) -> [&[Hand]; 2] {
        self.turns.hands()
    }
    pub fn cards(&self) -> impl ExactSizeIterator<Item = (Card, f64)> + '_ {
        self.turns.cards()
    }
    pub fn given(&self, side: usize, combo: u16) -> Option<[f64; 52]> {
        self.turns.given(side, combo)
    }

    /// The number of public cards has to match the decision street.
    /// A pair containing a public card cannot occupy a cell.
    pub fn cell(&self, node: usize, runout: &[Card], combo: u16, action: usize) -> Option<usize> {
        let at = self.tree().node(node)?;
        match (at.street(), runout) {
            (Street::Flop, []) => {
                let row = self.rows.get(node)?.as_ref()?;
                if action >= row.children.len() {
                    return None;
                }
                let hands = self.hands()[row.side];
                let index = hands.binary_search_by_key(&combo, |h| h.combo).ok()?;
                Some(row.cells.start + action * hands.len() + index)
            }
            (Street::Turn, [t]) | (Street::River, [t, _]) => {
                let child = self.turns.get(*t)?;
                child
                    .plan
                    .cell(node, runout.get(1).copied(), combo, action)
                    .map(|i| child.span.start + i)
            }
            _ => None,
        }
    }
}
