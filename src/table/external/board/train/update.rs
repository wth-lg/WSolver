//! Accumulate the actor's realization probability, including earlier
//! choices on this street only. Fold in every draw before clipping.

use super::{COMBOS, Policy};
use crate::table::external::{
    Rule,
    board::policy::{column, start},
};

impl Policy {
    // The tree lists every parent before its children, and each child
    // identifies an action. Convert conditional probabilities in place
    // after every worker has stopped reading the current profile.
    pub(super) fn accumulate(&mut self, average: &mut [f64], weight: f64) {
        let tree = &self.board.tree;
        for i in 1..tree.node_count() {
            let actor = tree.node(self.parent(i)).unwrap().actor();
            let mut prev = self.parent(i);
            while prev != 0 && tree.node(self.parent(prev)).unwrap().actor() != actor {
                prev = self.parent(prev);
            }
            let offset = start(i);
            let (prefix, here) = self.data.split_at_mut(offset);
            if prev != 0 {
                for (p, &reach) in here[..COMBOS].iter_mut().zip(column(prefix, prev)) {
                    *p *= reach;
                }
            }
            for (sum, &r) in average[offset..offset + COMBOS].iter_mut().zip(here.iter()) {
                *sum += r * weight;
            }
        }
    }

    pub(super) fn normalize(&mut self) {
        let mut total = [0.; COMBOS];
        for i in 0..self.board.tree.node_count() {
            let node = self.board.tree.node(i).unwrap();
            let n = node.choices().len();
            if n == 0 {
                continue;
            }
            total.fill(0.);
            for (_, c) in node.choices() {
                for (s, &v) in total.iter_mut().zip(self.probs(c.index())) {
                    *s += v;
                }
            }
            for (_, c) in node.choices() {
                let offset = start(c.index());
                for (p, &s) in self.data[offset..offset + COMBOS].iter_mut().zip(&total) {
                    *p = if s > 0. { *p / s } else { 1. / n as f64 };
                }
            }
        }
    }

    pub(super) fn update(
        &mut self,
        rule: Rule,
        t: u32,
        draws: usize,
        regret: &mut [f64],
        delta: &[f64],
    ) {
        let (pos, neg) = rule.factors(t - 1).unwrap_or((1., 1.));
        let weight = rule.weight(t) / draws as f64;
        let clip = rule.clips();
        for ((p, r), &d) in self.data.iter_mut().zip(regret).zip(delta) {
            let x = *r * if *r > 0. { pos } else { neg } + d * weight;
            *p = x.max(0.);
            *r = if clip { *p } else { x };
        }
        self.normalize();
    }
}
