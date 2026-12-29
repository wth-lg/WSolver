//! Resolve starting-street constraints once, in exact navigation column order.
use super::{Node, NodeKind};
use crate::{equity::symmetry::Permutation, navigation::Tree};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_index},
    range::{Combo, parse_range},
};

#[derive(Debug)]
pub(super) struct Fixed {
    node: usize,
    // At most 64 input rules. Each covered hand points to its last match.
    rows: Box<[Option<u8>]>,
    mixes: Box<[Box<[f32]>]>,
}

impl Fixed {
    pub(super) fn compile(
        tree: &Tree,
        starting: &[usize],
        board: &[Card],
        ranges: &[Vec<Combo>; 2],
    ) -> Result<Box<[Self]>, String> {
        let locks = &tree.spot().locks;
        let mut out = Vec::new();
        if locks.is_empty() {
            return Ok(Box::default());
        }
        for (d, &node) in tree.decisions().iter().zip(starting) {
            let mut rules = locks
                .iter()
                .enumerate()
                .filter(|(_, l)| l.line == d.line)
                .peekable();
            if rules.peek().is_none() {
                continue;
            }
            let range = &ranges[d.player];
            let mut rows = vec![None; range.len()];
            let mut mixes = Vec::new();
            for (index, rule) in rules {
                let error = |s: &str| format!("lock {}: {s}", index + 1);
                let mut selected = [rule.hands.is_none(); COMBOS];
                if let Some(text) = &rule.hands {
                    if text.contains(':') {
                        return Err(error("use unweighted hands"));
                    }
                    for hand in parse_range(text, board).map_err(|e| error(&e))? {
                        let [a, b] = hand.cards;
                        selected[combo_index(a, b)] = true;
                    }
                }
                let slot = u8::try_from(mixes.len()).map_err(|_| error("too many rules"))?;
                let mut matched = false;
                for (row, hand) in rows.iter_mut().zip(range) {
                    let [a, b] = hand.cards;
                    if selected[combo_index(a, b)] {
                        *row = Some(slot);
                        matched = true;
                    }
                }
                if !matched {
                    return Err(error("no selected hand in the acting range on this board"));
                }
                // Tree validated each exact key and the near-unit frequency sum.
                let total: f32 = rule.strategy.values().sum();
                let mut mix = vec![0.; d.choices.len()];
                for (key, &frequency) in &rule.strategy {
                    mix[d.choice(key)?.column] = frequency / total;
                }
                mixes.push(mix.into_boxed_slice());
            }
            out.push(Self {
                node,
                rows: rows.into_boxed_slice(),
                mixes: mixes.into_boxed_slice(),
            });
        }
        Ok(out.into_boxed_slice())
    }

    // Compare the final policies, since later rules can override earlier
    // ones and different rules can force the same mix. A free hand must
    // remain free, even if a fixed mix happens to be uniform.
    pub(super) fn preserved_by(&self, nodes: &[Node], p: &Permutation) -> bool {
        let NodeKind::Decision { player, .. } = nodes[self.node].kind else {
            unreachable!("only decisions have locks")
        };
        let map = p.rows(player);
        debug_assert_eq!(self.rows.len(), map.len());
        self.rows.iter().zip(map).all(|(&slot, &dest)| {
            let other = self.rows[usize::from(dest)];
            if slot == other {
                return true;
            }
            let (Some(a), Some(b)) = (slot, other) else {
                return false;
            };
            let bits = |i: u8| self.mixes[usize::from(i)].iter().map(|v| v.to_bits());
            bits(a).eq(bits(b))
        })
    }

    pub(super) fn bytes(&self) -> usize {
        size_of::<Self>()
            + size_of_val(&*self.rows)
            + size_of_val(&*self.mixes)
            + self.mixes.iter().map(|p| size_of_val(&**p)).sum::<usize>()
    }

    pub(super) fn at(locks: &[Self], node: usize) -> Option<&Self> {
        locks
            .binary_search_by_key(&node, |l| l.node)
            .ok()
            .map(|i| &locks[i])
    }

    pub(super) fn covers(&self, hand: usize) -> bool {
        self.rows[hand].is_some()
    }

    // Opponent policy_reach has already multiplied each free row by its reach.
    pub(super) fn apply(
        &self,
        out: &mut [f32],
        parent: &[f32],
        weighted: bool,
    ) -> Result<(), &'static str> {
        for (i, &slot) in self.rows.iter().enumerate() {
            let Some(slot) = slot else { continue };
            let weight = parent[i];
            for (a, &p) in self.mixes[usize::from(slot)].iter().enumerate() {
                let value = weight * p;
                // Keep at least the starting weight guard's single-seat headroom
                // for a prescribed positive branch, including earlier actions.
                if p > 0. && weight > 0. && value < 1e-24 {
                    return Err("positive locked reach is too small for compact f32 training");
                }
                out[a * self.rows.len() + i] = if weighted { value } else { p };
            }
        }
        Ok(())
    }
}
