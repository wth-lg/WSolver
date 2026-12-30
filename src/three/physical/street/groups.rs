//! Reweight a subset of the already evaluated next cards.
use super::{Card, StreetReport};
use crate::three::physical::{CardBreakdown, CardPrice, Distribution};

/// A nonempty group of compatible cards on the observed line.
#[derive(Debug)]
pub struct StreetGroup {
    pub count: usize,
    /// Chance of this group before any betting, given the board and filter.
    pub prior_probability: f64,
    /// Chance of taking the entire line given a card from this group.
    pub reach: f64,
    /// Chance of this group after the bets, undefined on an unplayed line.
    pub probability: Option<f64>,
    /// Move frequencies given the group and line, in legal move order.
    pub rates: Option<Vec<f64>>,
    /// Net ticks from the study start, when priced and reached.
    pub net: Option<[f64; 3]>,
}

impl StreetReport {
    /// Group by a suit, rank or arbitrary set of cards. Returns `None` if
    /// no compatible deal has a matching card. No game traversal is needed.
    pub fn group(&self, keep: impl Fn(Card) -> bool) -> Option<StreetGroup> {
        let mut count = 0;
        let mut prior = 0.;
        let mut joint = 0.;
        let mut mass = 0.;
        let mut net = [0.; 3];
        let mut actions = Vec::new();
        for row in self.rows.iter().filter(|row| keep(row.card)) {
            count += 1;
            prior += row.prior_probability;
            joint += row.prior_probability * row.reach;
            // The move and price already condition on all the bets.
            let p = row.probability.unwrap_or_default();
            mass += p;
            if let Some(rates) = &row.rates {
                if actions.is_empty() {
                    actions.resize(rates.len(), 0.);
                }
                for (sum, r) in actions.iter_mut().zip(rates) {
                    *sum += p * r;
                }
            }
            if let Some(price) = row.net {
                for (sum, v) in net.iter_mut().zip(price) {
                    *sum += p * v;
                }
            }
        }
        if count == 0 {
            return None;
        }
        let rates = (mass > 0.).then(|| {
            for a in &mut actions {
                *a /= mass;
            }
            actions
        });
        Some(StreetGroup {
            count,
            prior_probability: prior.min(1.),
            reach: (joint / prior).min(1.),
            probability: self.reach.filter(|r| *r > 0.).map(|_| mass.min(1.)),
            rates,
            net: self
                .net
                .filter(|_| mass > 0.)
                .map(|_| net.map(|v| v / mass)),
        })
    }

    /// Reuse a priced decision with positive reach in a next-card value report.
    pub fn prices(&self) -> Option<CardBreakdown> {
        let net = self.net?;
        let rows = self
            .rows
            .iter()
            .map(|row| CardPrice {
                card: row.card,
                value: Distribution {
                    probability: row.probability,
                    net: row.net,
                },
            })
            .collect();
        Some(CardBreakdown {
            net: Some(net),
            rows,
        })
    }
}
