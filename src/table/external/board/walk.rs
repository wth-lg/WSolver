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
    pub(super) fn scratch_len(&self) -> usize {
        let mut depth = 0;
        let tree = &self.board.tree;
        for i in 1..tree.node_count() {
            let mut j = i;
            let mut len = 0;
            while j > 0 {
                j = self.parent(j);
                len += 1;
            }
            depth = depth.max(len);
        }
        (2 * depth + 1) * COMBOS
    }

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
        let n = self.scratch_len();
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
        self.pass(&ranks, seat, opp, &mut delta, &mut work);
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

    /// Add one seat's differences to a reusable accumulation buffer.
    pub(super) fn pass(
        &self,
        ranks: &Ranks<'_>,
        seat: usize,
        opp: usize,
        delta: &mut [f64],
        work: &mut [f64],
    ) {
        let (out, rest) = work.split_at_mut(COMBOS);
        Walk {
            policy: self,
            ranks,
            seat,
            opp,
            delta,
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

struct Walk<'a, 'd> {
    policy: &'a Policy,
    ranks: &'a Ranks<'d>,
    seat: usize,
    opp: usize,
    delta: &'a mut [f64],
}

impl Walk<'_, '_> {
    fn visit(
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
                let delta = &mut self.delta[start(i)..start(i) + COMBOS];
                for h in 0..COMBOS {
                    out[h] += child[h] * p[h];
                    delta[h] += child[h];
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
        if actor == self.seat {
            for (_, next) in node.choices() {
                let base = start(next.index());
                for (d, &v) in self.delta[base..base + COMBOS].iter_mut().zip(out.iter()) {
                    *d -= v;
                }
            }
        }
    }
}
