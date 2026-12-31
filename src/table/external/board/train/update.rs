//! Accumulate the actor's realization probability, including earlier
//! choices on this street only. Fold in every draw before clipping.

use super::{COMBOS, Policy};
use crate::table::external::{
    Rule,
    board::policy::{column, start},
};

use crate::postflop::update::{Predictive, Regret, Schedule};

/// All variants here use the same simultaneous traversal. Predictive
/// variants repeat local immediate regret. They do not predict the
/// entire continuation or alternate player updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Algorithm {
    Base(Rule),
    Stock,
    Hs15,
    Hs30,
    Predictive(Predictive),
}

impl From<Rule> for Algorithm {
    fn from(rule: Rule) -> Self {
        Self::Base(rule)
    }
}

pub(super) struct Factors {
    pub keep: f64,
    pub add: f64,
    weight: f64,
    regret: Regret<f64>,
    predict: Option<(f64, f64)>,
}

impl Algorithm {
    pub(super) fn factors(self, t: u32, horizon: u32) -> Result<Factors, &'static str> {
        let method = match self {
            Self::Base(r) => {
                let (positive, negative) = r.factors(t - 1).unwrap_or((1., 1.));
                let regret = if r.clips() {
                    Regret::Clipped(positive)
                } else {
                    Regret::Signed { positive, negative }
                };
                return Ok(Factors {
                    keep: 1.,
                    add: r.average_weight(t),
                    weight: r.weight(t),
                    regret,
                    predict: None,
                });
            }
            Self::Predictive(rule) => {
                let c = rule.weights(t);
                return Ok(Factors {
                    keep: c.average,
                    add: 1.,
                    weight: 1.,
                    regret: Regret::Clipped(c.observed),
                    predict: Some((c.next, c.lambda)),
                });
            }
            Self::Stock => Schedule::Stock,
            Self::Hs15 => Schedule::Hs15,
            Self::Hs30 => Schedule::Hs30,
        };
        let (regret, keep) = method.coefficients(t, horizon)?;
        Ok(Factors {
            keep,
            add: 1.,
            weight: 1.,
            regret,
            predict: None,
        })
    }
}

impl Policy {
    // The tree lists every parent before its children, and each child
    // identifies an action. Convert conditional probabilities in place
    // after every worker has stopped reading the current profile.
    pub(super) fn accumulate(&mut self, average: &mut [f64], keep: f64, weight: f64) {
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
                *sum = keep * *sum + r * weight;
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

    pub(super) fn update(&mut self, c: Factors, draws: usize, regret: &mut [f64], delta: &[f64]) {
        let weight = c.weight / draws as f64;
        for ((p, r), &d) in self.data.iter_mut().zip(regret).zip(delta) {
            let now = d * weight;
            *r = match c.regret {
                Regret::Clipped(k) => (k * *r + now).max(0.),
                Regret::Signed { positive, negative } => {
                    let k = if *r > 0. { positive } else { negative };
                    k * *r + now
                }
            };
            *p = match c.predict {
                Some((next, lambda)) => (next * *r + lambda * now).max(0.),
                None => r.max(0.),
            };
        }
        self.normalize();
    }
}
