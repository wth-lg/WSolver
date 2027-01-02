use super::Hand;
use super::{AtomicBool, Card, Engine, Ordering, Plan, Solution, ThreadPool, sweep::Work};
use crate::table::{Action, streets::Node};
use rayon::prelude::*;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub action: Action,
    pub frequency: f64,
    /// Net ticks since the start of this solve, forced choice then average play.
    pub played: f64,
    /// Same choice, then the best response at all later decisions.
    pub improved: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub combo: u16,
    /// Conditional chance of the public card (if any) and all opposing
    /// actions given the private hand. Excludes the actor's own choices.
    pub support: f64,
    /// Unconditional mass reaching the decision with this hand.
    /// Zero means only hypothetical prices are available here.
    pub reach: f64,
    pub offers: Vec<Offer>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Decision {
    pub node: usize,
    pub card: Option<Card>,
    /// Seat at the original table.
    pub seat: usize,
    pub reach: f64,
    /// Excludes blocked pairs and those with no opposing support.
    pub hands: Vec<Pair>,
}

impl Decision {
    pub fn hand(&self, id: u16) -> Option<&Pair> {
        self.hands
            .binary_search_by_key(&id, |h| h.combo)
            .ok()
            .map(|i| &self.hands[i])
    }
    /// Up to five distinct private hands to practise here. Each draw uses
    /// the remaining reach weights. Keep the same round to repeat a drill.
    /// This is a teaching sample, not an estimator for the whole range.
    pub fn practice_hands(&self, round: u32) -> Result<Vec<u16>, &'static str> {
        self.practice_matching(round, |_| true)
    }

    /// Draw without replacement inside the requested hand group. A short
    /// group returns every reached member once, in the order drawn.
    pub fn practice_matching(
        &self,
        round: u32,
        include: impl Fn(u16) -> bool,
    ) -> Result<Vec<u16>, &'static str> {
        if self
            .hands
            .iter()
            .any(|h| !h.reach.is_finite() || h.reach < 0.)
        {
            return Err("Practice needs finite, nonnegative hand weights.");
        }
        let mut left: Vec<_> = self
            .hands
            .iter()
            .filter(|h| h.reach > 0. && include(h.combo))
            .collect();
        if left.is_empty() {
            return Err("No matching hands reach this choice. Try another group or move.");
        }
        let salt = (self.node as u64).wrapping_mul(0x94d0_49bb_1331_11eb)
            ^ (self.seat as u64).rotate_left(48)
            ^ (u64::from(self.card.unwrap_or(52)) << 32);
        let mut stream = crate::play::Random(salt ^ u64::from(round));
        let mut deals = Vec::with_capacity(left.len().min(5));
        while !left.is_empty() && deals.len() < 5 {
            let i = stream.pick(left.iter().map(|h| h.reach))?;
            deals.push(left.remove(i).combo);
        }
        Ok(deals)
    }

    /// Frequencies of the acting range at this node. A line the players
    /// never take has no conditional range.
    pub fn mix(&self) -> Option<Vec<(Action, f64)>> {
        if self.reach <= 0. {
            return None;
        }
        Some(
            self.hands
                .first()?
                .offers
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mass = self
                        .hands
                        .iter()
                        .map(|h| h.reach * h.offers[i].frequency)
                        .sum::<f64>();
                    (p.action, mass / self.reach)
                })
                .collect(),
        )
    }
}

impl Plan {
    pub(super) fn support(
        &self,
        side: usize,
        river: Option<usize>,
        opp: &[f64],
        pool: &ThreadPool,
    ) -> Vec<f64> {
        let q = &self.cards.chance;
        let x = &q.hands[side];
        let y = &q.hands[1 - side];
        let mut support = vec![0.; x.len()];
        if let Some(i) = river {
            let r = &self.cards.rivers[i];
            let other = &r.order[1 - side];
            if other.is_empty() {
                return support;
            }
            let weights: Vec<_> = other
                .iter()
                .map(|h| y[h.index].weight * opp[h.index])
                .collect();
            for (i, h) in r.order[side].iter().enumerate() {
                let p = r
                    .row(side, i, [x, y])
                    .zip(&weights)
                    .map(|(a, b)| a * b)
                    .sum::<f64>();
                support[h.index] = x[h.index].weight * p / x[h.index].probability;
            }
        } else {
            pool.install(|| {
                support.par_iter_mut().zip(x).for_each(|(dst, h)| {
                    let mut mass = 0.;
                    for (k, &v) in y.iter().zip(opp) {
                        if let Some(cards) = h.together(k) {
                            mass += k.weight
                                * v
                                * q.folded.free(&cards).expect("different off-board cards");
                        }
                    }
                    *dst = (h.weight * mass / q.total) / h.probability;
                })
            });
        }
        support
    }
}

impl Solution {
    /// Inspect a public decision against the solution's average behavior.
    /// Turn choices integrate every future card. A specific river requires
    /// only one board's traversal. No sampled private deal is shown.
    pub fn inspect(
        &self,
        node: usize,
        card: Option<Card>,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Decision>, &'static str> {
        inspect(&self.plan, &self.policy, node, card, pool, stop)
    }
}

pub(super) fn inspect(
    p: &Arc<Plan>,
    policy: &[f64],
    node: usize,
    card: Option<Card>,
    pool: &ThreadPool,
    stop: &AtomicBool,
) -> Result<Option<Decision>, &'static str> {
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let base = p.actions(node, card)?.start;
    let row = p.rows[node].as_ref().unwrap();
    let s = row.side;
    let widths = p.cards.chance.hands().map(<[_]>::len);
    let river = card.and_then(|c| p.cards.cards().position(|r| r == c));
    let w = if let Some(i) = river {
        let mut work = Work::new(p.tree.node_count(), widths, true);
        work.card(p, i, s, policy, true);
        work
    } else {
        let mut e = Engine::new(p.clone(), p.sweep_bytes())?;
        if !e.pass(s, policy, pool, stop, true) {
            return Ok(None);
        }
        e.turn
    };
    let m = widths[1 - s];
    let opp = &w.reach[1 - s][node * m..(node + 1) * m];
    let support = p.support(s, river, opp, pool);
    if stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let at = p.tree.node(node).unwrap();
    Ok(Some(priced(
        at,
        card,
        p.cards.chance.seats[s],
        &policy[base..],
        &p.cards.chance.hands[s],
        &support,
        &w,
    )))
}

pub(super) fn priced(
    at: Node<'_>,
    card: Option<Card>,
    seat: usize,
    policy: &[f64],
    range: &[Hand],
    support: &[f64],
    w: &Work,
) -> Decision {
    let s = at.actor().unwrap();
    let node = at.index();
    let n = range.len();
    let choices: Vec<_> = at.choices().collect();
    let mut reach = 0.;
    let mut hands = Vec::with_capacity(n);
    for (i, (&support, h)) in support.iter().zip(range).enumerate() {
        if support <= 0. {
            continue;
        }
        let weight = h.probability * support * w.reach[s][node * n + i];
        reach += weight;
        let offers = choices
            .iter()
            .enumerate()
            .map(|(a, (action, child))| {
                let j = child.index() * n + i;
                Offer {
                    action: *action,
                    frequency: policy[a * n + i],
                    played: w.values[j] / support,
                    improved: w.best[j] / support,
                }
            })
            .collect();
        hands.push(Pair {
            combo: h.combo,
            support,
            reach: weight,
            offers,
        });
    }
    Decision {
        node,
        card,
        seat,
        reach,
        hands,
    }
}
