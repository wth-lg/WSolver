//! One row for the public history and the two cards in the acting
//! player's hand. An edge's child index selects one vector of weights.
//! No other seat's cards or future board can index this table.

use super::{Board, COMBOS};
use crate::table::{Action, streets::Node};
use chop_solver::equity::combo_cards;
use std::sync::Arc;

pub(super) fn start(child: usize) -> usize {
    (child - 1) * COMBOS
}
pub(super) fn column(v: &[f64], child: usize) -> &[f64] {
    let i = start(child);
    &v[i..i + COMBOS]
}

pub(super) fn zeros(len: usize) -> Result<Vec<f64>, &'static str> {
    let mut v = Vec::new();
    v.try_reserve_exact(len)
        .map_err(|_| "Cannot reserve the strategy buffer.")?;
    v.resize(len, 0.);
    Ok(v)
}

/// Fixed strategy for a single known board. The owned buffer excludes
/// earlier strategies, private samples and any training scratch space.
pub struct Policy {
    pub(super) board: Arc<Board>,
    pub(super) data: Vec<f64>,
    parent: Vec<usize>,
}

impl Board {
    /// Additional payload for one policy, including the parent index.
    pub fn policy_bytes(&self) -> usize {
        let n = self.tree.node_count();
        n * size_of::<usize>() + (n - 1) * COMBOS * size_of::<f64>()
    }

    pub(super) fn legal_hand(&self, id: usize) -> bool {
        id < COMBOS && combo_cards(id).iter().all(|c| !self.cards.contains(c))
    }
}

impl Policy {
    /// Assign the same probability to every legal action. The limit
    /// is in bytes for the policy only, excluding the shared board.
    pub fn uniform(board: Arc<Board>, limit: usize) -> Result<Self, &'static str> {
        let bytes = board.policy_bytes();
        if bytes > limit || bytes > crate::MAX_SOLVE_MIB << 20 {
            return Err(
                "Use fewer bet sizes or increase the policy budget within the local limit.",
            );
        }
        let n = board.tree.node_count();
        let mut data = zeros((n - 1) * COMBOS)?;
        let mut parent = vec![0; n];
        for i in 0..n {
            let node = board.tree.node(i).unwrap();
            let k = node.choices().len();
            for (_, child) in node.choices() {
                let j = child.index();
                parent[j] = i;
                let offset = start(j);
                data[offset..offset + COMBOS].fill(1. / k as f64);
            }
        }
        Ok(Self {
            board,
            data,
            parent,
        })
    }
    pub fn board(&self) -> &Board {
        &self.board
    }
    pub(super) fn parent(&self, index: usize) -> usize {
        self.parent[index]
    }
    pub(super) fn probs(&self, child: usize) -> &[f64] {
        column(&self.data, child)
    }

    fn check(&self, index: usize, id: usize) -> Result<Node<'_>, &'static str> {
        if !self.board.legal_hand(id) {
            return Err("Choose a private hand that avoids the board.");
        }
        self.board
            .tree
            .node(index)
            .filter(|n| n.actor().is_some())
            .ok_or("Choose a decision on this board.")
    }

    /// In public action order. Check the hand's prior weight before
    /// treating a probability as guidance in an actual line.
    pub fn row(&self, index: usize, id: usize) -> Result<Vec<f64>, &'static str> {
        let node = self.check(index, id)?;
        Ok(node
            .choices()
            .map(|(_, c)| self.probs(c.index())[id])
            .collect())
    }

    /// Replace a single row of a fixed profile. Normalize once after
    /// checking every entry. A failed edit leaves the table unchanged.
    pub fn set(&mut self, index: usize, id: usize, w: &[f64]) -> Result<(), &'static str> {
        let n = self.check(index, id)?;
        let sum = w.iter().sum::<f64>();
        if w.len() != n.choices().len() || !sum.is_normal() || w.iter().any(|&v| v < 0.) {
            return Err("Use one nonnegative finite weight per move and a positive total.");
        }
        for ((_, child), &v) in self.board.tree.node(index).unwrap().choices().zip(w) {
            self.data[start(child.index()) + id] = v / sum;
        }
        Ok(())
    }

    pub(super) fn path(&self, index: usize) -> Result<Vec<usize>, &'static str> {
        let mut i = index;
        if i >= self.parent.len() {
            return Err("Choose a point in this betting tree.");
        }
        let mut p = Vec::new();
        while i != 0 {
            p.push(i);
            i = self.parent[i];
        }
        p.reverse();
        Ok(p)
    }

    /// Earlier actions on this street in the order in which they occurred.
    pub fn actions(&self, index: usize) -> Result<Vec<(usize, Action)>, &'static str> {
        let tree = &self.board.tree;
        Ok(self
            .path(index)?
            .into_iter()
            .map(|c| {
                let n = tree.node(self.parent(c)).unwrap();
                let (a, _) = n.choices().find(|(_, x)| x.index() == c).unwrap();
                (n.actor().unwrap(), a)
            })
            .collect())
    }

    /// One likelihood per seat and physical pair after replaying the
    /// selected actions. Includes all preceding streets. The public
    /// cards are removed. Other private hands must still be combined
    /// jointly with these weights before computing a conditional mean.
    pub fn reach(&self, index: usize) -> Result<Vec<Vec<f64>>, &'static str> {
        let path = self.path(index)?;
        let mut rows = self.board.line.weights.clone();
        for id in (0..COMBOS).filter(|&i| !self.board.legal_hand(i)) {
            for row in &mut rows {
                row[id] = 0.;
            }
        }
        for child in path {
            let p = self.board.tree.node(self.parent(child)).unwrap();
            let actor = p.actor().unwrap();
            for (w, &prob) in rows[actor].iter_mut().zip(self.probs(child)) {
                *w *= prob;
            }
        }
        Ok(rows)
    }
}
