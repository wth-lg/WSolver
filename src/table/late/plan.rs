use super::{Deal, Observation};
use crate::table::{
    heads_up::CLASSES,
    streets::{Street, Tree},
};

pub(super) const NODES: usize = 177;
pub(super) const DECISIONS: usize = 86;
pub(super) const FEATURES: usize = 16;
pub(super) const FLOP_ROWS: usize = CLASSES * FEATURES;

/// Local flop row by acting seat. Keep this separate from terminal strengths.
pub(super) fn keys(deal: &Deal) -> [usize; 3] {
    std::array::from_fn(|s| {
        let key = deal.observe(s + 3, Street::Flop).unwrap();
        usize::from(key.class) + CLASSES * key.flop.unwrap().index()
    })
}

pub(super) struct Plan {
    pub tree: Tree,
    pub branches: Vec<Branch>,
    pub rows: usize,
    // Three ordinal ranks (0..=2) index a terminal payoff table. Include
    // unused orderings to avoid extra branches when looking up a runout.
    payouts: Vec<Vec<(usize, [f64; 3])>>,
}

#[derive(Clone, Copy)]
pub(super) struct Branch {
    pub node: usize,
    pub first: usize,
    pub len: usize,
    /// 0=BTN, 1=SB, 2=BB.
    pub actor: usize,
    pub flop: bool,
    pub start: usize,
    /// Previous action by this seat, as (branch index, action).
    pub prior: Option<(usize, usize)>,
}

impl Branch {
    pub fn row(self, keys: &[usize; 3]) -> usize {
        self.start + keys[self.actor] % self.rows()
    }

    pub fn rows(self) -> usize {
        if self.flop { FLOP_ROWS } else { CLASSES }
    }

    pub fn index(self, key: Observation) -> Option<usize> {
        if key.flop.is_some() != self.flop || usize::from(key.class) >= CLASSES {
            return None;
        }
        Some(self.start + usize::from(key.class) + CLASSES * key.flop.map_or(0, |f| f.index()))
    }
}

impl Plan {
    pub fn new() -> Result<Self, &'static str> {
        let tree = Tree::button_and_blinds(NODES)?;
        let mut branches = Vec::with_capacity(DECISIONS);
        let mut payouts: Vec<_> = (0..27)
            .map(|_| Vec::with_capacity(NODES - DECISIONS))
            .collect();
        let mut rows = 0;
        let mut prior = [[None; 3]; NODES];
        for node in 0..tree.node_count() {
            let n = tree.node(node).unwrap();
            if let Some(seat) = n.actor() {
                let actor = seat - 3;
                let b = Branch {
                    node,
                    actor,
                    first: n.choices().next().unwrap().1.index(),
                    len: n.choices().len(),
                    flop: n.street() == Street::Flop,
                    start: rows,
                    prior: prior[node][actor],
                };
                for (a, (_, child)) in n.choices().enumerate() {
                    prior[child.index()] = prior[node];
                    prior[child.index()][actor] = Some((branches.len(), a));
                }
                rows += b.rows();
                branches.push(b);
            } else {
                for (code, output) in payouts.iter_mut().enumerate() {
                    let strengths = [0, 0, 0, code / 9, code / 3 % 3, code % 3];
                    let v = n.settle(&strengths)?.net;
                    output.push((node, [v[3] as f64, v[4] as f64, v[5] as f64]));
                }
            }
        }
        if tree.node_count() != NODES || branches.len() != DECISIONS {
            return Err("unexpected button and blinds tree dimensions");
        }
        Ok(Self {
            tree,
            branches,
            rows,
            payouts,
        })
    }

    pub fn leaves(&self, d: &Deal) -> &[(usize, [f64; 3])] {
        let [_, _, _, b, s, g] = d.ranks();
        &self.payouts[usize::from(9 * b + 3 * s + g)]
    }
}
