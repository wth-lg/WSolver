use super::Chips;
use super::{AtomicBool, Card, Decision, Pair, Solution, ThreadPool};
use crate::table::{Action, streets::Node};

/// Value of forcing the action, then playing the average policy.
/// All amounts are in big blinds. Loss compares moves at this decision.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub action: Action,
    pub frequency: f64,
    pub add: f64,
    pub net: f64,
    pub from_here: f64,
    pub loss: f64,
}

/// A public choice priced for both the reached range and individual hands.
pub struct Reading {
    decision: Decision,
    before: f64,
    blind: f64,
    paid: f64,
    pot: f64,
    left: f64,
    extra: Vec<f64>,
}

impl Reading {
    pub fn decision(&self) -> &Decision {
        &self.decision
    }
    pub fn pot(&self) -> f64 {
        self.pot
    }
    pub fn paid(&self) -> f64 {
        self.paid
    }
    pub fn left(&self) -> f64 {
        self.left
    }

    fn prices(&self, hand: &Pair) -> Vec<Price> {
        let top = hand
            .offers
            .iter()
            .map(|m| m.played)
            .fold(f64::NEG_INFINITY, f64::max);
        hand.offers
            .iter()
            .zip(&self.extra)
            .map(|(a, &add)| {
                let net = a.played / self.blind - self.before;
                Price {
                    action: a.action,
                    frequency: a.frequency,
                    add,
                    net,
                    from_here: net + self.paid,
                    loss: (top - a.played) / self.blind,
                }
            })
            .collect()
    }

    /// The actor may have zero reach if they never chose an earlier
    /// action with this hand. Check the original [Pair::reach] separately.
    pub fn hand(&self, combo: u16) -> Option<Vec<Price>> {
        Some(self.prices(self.decision.hand(combo)?))
    }

    /// Force every reached hand to use each move in turn. Loss is relative
    /// to the best common move in this list, not a separate choice per hand.
    pub fn range(&self) -> Option<Vec<Price>> {
        let mut hands = self.decision.hands.iter().filter(|h| h.reach > 0.);
        let mut all = hands.next()?.clone();
        for a in &mut all.offers {
            a.frequency *= all.reach;
            a.played *= all.reach;
        }
        for h in hands {
            for (total, a) in all.offers.iter_mut().zip(&h.offers) {
                total.frequency += h.reach * a.frequency;
                total.played += h.reach * a.played;
            }
        }
        for a in &mut all.offers {
            a.frequency /= self.decision.reach;
            a.played /= self.decision.reach;
        }
        Some(self.prices(&all))
    }
}

impl Solution {
    /// Keep wagers before the turn separate from the joint engine's
    /// payments. Folding is zero from this decision, even on the river.
    pub fn read(
        &self,
        index: usize,
        card: Option<Card>,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Reading>, &'static str> {
        let Some(decision) = self.inspect(index, card, pool, stop)? else {
            return Ok(None);
        };
        let at = self.plan.tree().node(index).unwrap();
        Ok(Some(Reading::from_decision(
            decision,
            at,
            self.plan.chips(),
        )))
    }
}

impl Reading {
    pub(super) fn from_decision(decision: Decision, at: Node<'_>, chips: Chips) -> Self {
        let s = at.actor().unwrap();
        let blind = f64::from(chips.blind);
        let before = f64::from(chips.paid[s]) / blind;
        let committed = at.committed()[s];
        let paid = before + f64::from(committed) / blind;
        let left = f64::from(chips.left[s] - committed) / blind;
        let pot = (f64::from(chips.pot)
            + at.committed().iter().map(|&x| f64::from(x)).sum::<f64>())
            / blind;
        let extra = at
            .choices()
            .map(|(_, next)| f64::from(next.committed()[s] - committed) / blind)
            .collect();
        Reading {
            decision,
            before,
            blind,
            paid,
            pot,
            left,
            extra,
        }
    }
}
