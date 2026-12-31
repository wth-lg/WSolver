//! Sum over actions for a fixed draw. Propagate the second free
//! player's reach as a vector and the sampled seats' reach as a
//! scalar. Never multiply the traverser's own action probabilities
//! into a regret. All earlier streets are held fixed.

use super::{
    COMBOS, Policy, Ranks, Value,
    policy::{column, start, zeros},
};
use crate::table::streets::Node;

/// Regret differences from one draw, with no private sampling of
/// either member of the chosen pair. Values are unnormalized. The
/// common constant cancels when comparing passes with the same pair.
pub struct Change<'a> {
    policy: &'a Policy,
    seat: usize,
    root: Vec<Value>,
    delta: Vec<f64>,
}

impl Change<'_> {
    /// Weighted net and weight, in physical hand order. The hero's
    /// earlier range is omitted and must be applied for range means.
    pub fn root(&self) -> &[Value] {
        &self.root
    }

    pub fn differences(&self, index: usize, id: usize) -> Option<Vec<f64>> {
        let node = self.policy.board.tree.node(index)?;
        if node.actor() != Some(self.seat) || !self.policy.board.legal_hand(id) {
            return None;
        }
        Some(
            node.choices()
                .map(|(_, c)| column(&self.delta, c.index())[id])
                .collect(),
        )
    }
}

impl Policy {
    /// Inspect one simultaneous update for a fixed ordered pair.
    /// Include the drawing correction in both root fields. A draw
    /// with no compatible hidden hands contributes zero.
    pub fn change(
        &self,
        pair: [usize; 2],
        seed: u64,
        proposal: u64,
        limit: usize,
    ) -> Result<Option<Change<'_>>, &'static str> {
        let n = self.board.scratch_len();
        let bytes =
            (n + self.data.len()) * size_of::<f64>() + COMBOS * size_of::<Value>() + (1 << 20);
        if bytes > limit {
            return Err("Allow more space for one draw or reduce the betting tree.");
        }
        let Some(draw) = self.board.deck()?.draw(pair, seed, proposal)? else {
            return Ok(None);
        };
        let ranks = draw.ranks();
        let [seat, opp] = pair;
        let mut delta = zeros(self.data.len())?;
        let mut work = zeros(n)?;
        let weights = &self.board.line.weights[opp];
        self.pass(&ranks, seat, opp, &mut delta, &mut work, None);
        let mut root = vec![Value::default(); COMBOS];
        ranks.sweep(weights, false, |i, _, m| {
            root[i] = Value {
                net: work[i],
                mass: m.total * draw.weight(),
            };
        });
        Ok(Some(Change {
            policy: self,
            seat,
            root,
            delta,
        }))
    }

    /// Write one seat's differences to a reusable buffer. Skipped actions must start at zero unless recording the visited columns.
    pub(super) fn pass(
        &self,
        ranks: &Ranks<'_>,
        seat: usize,
        opp: usize,
        delta: &mut [f64],
        work: &mut [f64],
        visited: Option<&mut Vec<usize>>,
    ) {
        let (out, rest) = work.split_at_mut(COMBOS);
        Walk {
            policy: self,
            ranks,
            seat,
            opp,
            delta,
            visited,
        }
        .visit(
            self.board.tree.root(),
            ranks.draw().weight(),
            &self.board.line.weights[opp],
            out,
            rest,
        )
    }
}

pub(super) struct Walk<'a, 'd> {
    pub(super) policy: &'a Policy,
    pub(super) ranks: &'a Ranks<'d>,
    pub(super) seat: usize,
    pub(super) opp: usize,
    pub(super) delta: &'a mut [f64],
    pub(super) visited: Option<&'a mut Vec<usize>>,
}

impl Walk<'_, '_> {
    pub(super) fn visit(
        &mut self,
        node: Node<'_>,
        factor: f64,
        other: &[f64],
        out: &mut [f64],
        work: &mut [f64],
    ) {
        out.fill(0.);
        let Some(actor) = node.actor() else {
            self.ranks.terminal(node, self.seat, other, |i, value| {
                out[i] = factor * value.net
            });
            return;
        };
        let (child, rest) = work.split_at_mut(COMBOS);
        let (reach, rest) = rest.split_at_mut(COMBOS);
        for (_, next) in node.choices() {
            let i = next.index();
            let p = self.policy.probs(i);
            if actor == self.seat {
                self.visit(next, factor, other, child, rest);
                for h in 0..COMBOS {
                    out[h] += child[h] * p[h];
                }
                if !self.delta.is_empty() {
                    // Each action has exactly one parent and one actor.
                    // It can be written only once for this draw.
                    let base = start(i);
                    if let Some(list) = &mut self.visited {
                        list.push(base);
                    }
                    self.delta[base..base + COMBOS].copy_from_slice(child);
                }
            } else {
                if actor == self.opp {
                    for h in 0..COMBOS {
                        reach[h] = other[h] * p[h];
                    }
                    self.visit(next, factor, reach, child, rest);
                } else {
                    let [a, b] = self.ranks.draw().hands[actor];
                    let prob = p[chop_solver::equity::combo_index(a, b)];
                    if prob == 0. {
                        continue;
                    }
                    self.visit(next, factor * prob, other, child, rest);
                }
                for h in 0..COMBOS {
                    out[h] += child[h];
                }
            }
        }
        if actor == self.seat && !self.delta.is_empty() {
            for (_, next) in node.choices() {
                let base = start(next.index());
                for (d, &v) in self.delta[base..base + COMBOS].iter_mut().zip(out.iter()) {
                    *d -= v;
                }
            }
        }
    }
}
