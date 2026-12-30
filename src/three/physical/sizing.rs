//! Compare subsets of the active player's bets or raises at one decision.
//! This holds the ranges reaching it and all later play fixed. Each hand
//! picks its own best remaining action. Values are in solver ticks.
mod batch;
mod menu;
mod summary;
mod trials;
use super::{Analysis, Card};
use crate::table::Action;
pub use batch::{Activity, Batch};
pub use menu::Menu;
pub use summary::{Difference, Outcome, Ranking};
pub use trials::{Comparison, Progress, Trial};

/// A hand that loses value, before scaling by its share.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub cards: [Card; 2],
    pub share: f64,
    pub from: Action,
    pub to: Action,
    pub loss: f64,
}

#[derive(Debug)]
pub struct Row {
    /// Total commitments on this street. Any legal check, fold and call
    /// are always retained, including calls for the rest of a short stack.
    pub sizes: Vec<u32>,
    /// Conditional EV with each hand taking its best available action.
    pub value: f64,
    /// Difference from best play at this decision with every size.
    pub loss: f64,
    /// Share of arriving hands whose best price strictly decreases.
    pub affected: f64,
    /// Frequency of the removed actions in the original mixed strategy.
    pub removed: f64,
    pub largest: Option<Change>,
}

#[derive(Debug)]
pub struct Review {
    pub seat: usize,
    /// Probability of this exact public board and betting history.
    pub probability: f64,
    /// Value of the original mix conditional on reaching this decision.
    pub played: f64,
    /// Includes keeping none and keeping every aggressive action.
    pub rows: Vec<Row>,
}

impl Review {
    /// Minimum local loss among the subsets with this many sizes.
    /// Exact ties favor the first subset in ascending bit-mask order.
    pub fn best(&self, count: usize) -> Option<&Row> {
        self.rows
            .iter()
            .filter(|r| r.sizes.len() == count)
            .min_by(|a, b| a.loss.total_cmp(&b.loss))
    }
}

impl Analysis {
    /// Subset maxima take one comparison per hand per additional subset.
    /// At most five distinct sizes and 32 subsets are possible. This does
    /// not retrain any player or estimate a multiplayer equilibrium loss.
    pub fn sizes(&self) -> Result<Review, &'static str> {
        self.visit_sizes(|_, _| {})
    }

    /// Hands losing value under one of the menu choices, in range order.
    /// A tied best action that remains available has no cost and is skipped.
    pub fn size_changes(&self, keep: &[u32]) -> Result<Vec<Change>, &'static str> {
        let mut lost = Vec::new();
        let summary = self.visit_sizes(|sizes, change| {
            if sizes == keep {
                lost.push(change)
            }
        })?;
        if !summary.rows.iter().any(|r| r.sizes == keep) {
            return Err("select available bet sizes in increasing order");
        }
        Ok(lost)
    }

    fn visit_sizes(&self, mut record: impl FnMut(&[u32], Change)) -> Result<Review, &'static str> {
        let d = &self.decision;
        let rates = d.rates.as_deref().ok_or("no hands take this line")?;
        let reach = d
            .reach
            .filter(|&p| p > 0.)
            .ok_or("no hands take this line")?;
        let actions = &self.actions;
        let passive = actions
            .iter()
            .take_while(|a| !matches!(a, Action::RaiseTo(_)))
            .count();
        let sizes = actions.len() - passive;
        if sizes == 0 {
            return Err("there is no bet or raise here");
        }
        if sizes > 5
            || passive == 0
            || rates.len() != actions.len()
            || self.prices.len() != d.hands.len()
        {
            return Err("inconsistent action prices");
        }
        let mut rows = (0..1usize << sizes)
            .map(|mask| {
                let mut kept = Vec::with_capacity(mask.count_ones() as usize);
                let mut removed = 0.;
                for (bit, a) in actions[passive..].iter().enumerate() {
                    let Action::RaiseTo(amount) = *a else {
                        return Err("unexpected move after a bet size");
                    };
                    if mask & (1 << bit) != 0 {
                        kept.push(amount);
                    } else {
                        removed += rates[passive + bit];
                    }
                }
                Ok(Row {
                    sizes: kept,
                    value: 0.,
                    loss: 0.,
                    affected: 0.,
                    removed,
                    largest: None,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut played = 0.;
        for (hand, price) in d.hands.iter().zip(&self.prices) {
            if hand.lock.is_some() {
                return Err("remove locks at this decision before comparing sizes");
            }
            let Some(share) = hand.share.filter(|&s| s > 0.) else {
                continue;
            };
            let p = price
                .as_ref()
                .filter(|p| p.after.len() == actions.len())
                .ok_or("missing action prices")?;
            played += share * p.policy;
            // A subset without its highest bit has already been evaluated.
            // Resolve equal prices in favor of the earlier legal action.
            let mut choice = [0usize; 32];
            for i in 1..passive {
                if p.after[i] > p.after[choice[0]] {
                    choice[0] = i;
                }
            }
            for mask in 1..rows.len() {
                let bit = mask.ilog2() as usize;
                let prev = choice[mask ^ (1 << bit)];
                let next = passive + bit;
                choice[mask] = if p.after[next] > p.after[prev] {
                    next
                } else {
                    prev
                };
            }
            let from = choice[rows.len() - 1];
            for (row, to) in rows.iter_mut().zip(choice) {
                row.value += share * p.after[to];
                let loss = p.after[from] - p.after[to];
                if loss > 0. {
                    row.loss += share * loss;
                    row.affected += share;
                    let change = Change {
                        cards: hand.cards,
                        share,
                        from: actions[from],
                        to: actions[to],
                        loss,
                    };
                    record(&row.sizes, change);
                    if row.largest.is_none_or(|x| x.loss < loss) {
                        row.largest = Some(change);
                    }
                }
            }
        }
        Ok(Review {
            seat: d.seat,
            probability: d.board_chance * reach,
            played,
            rows,
        })
    }
}
