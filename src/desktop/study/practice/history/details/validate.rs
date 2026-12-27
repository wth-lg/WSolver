//! Validate a recorded single street without loading a game or trusting row indices.
use super::*;
use crate::desktop::model::menus::MAX_ACTIONS;

#[derive(Serialize, Deserialize)]
#[serde(remote = "Kind", rename_all = "snake_case")]
enum Verb {
    Check,
    Bet,
    Fold,
    Call,
    Raise,
    AllIn,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Action", deny_unknown_fields)]
pub(super) struct Move {
    #[serde(with = "Verb")]
    kind: Kind,
    amount: f32,
}

// The desktop accepts two raises after an optional check and a bet.
// Match the tree's minimum chip difference, including short all-ins.
const SAME: f32 = 0.001;

impl Snapshot {
    pub(in super::super) fn valid(&self, row: &Answer) -> bool {
        let n = self.choices.len();
        if !(1..=MAX_ACTIONS).contains(&n)
            || self.chosen >= n
            || self.line.len() > 4
            || self.line.len() % 2 != usize::from(row.ip)
            || !(self.start_pot > 0. && self.start_pot <= disk::MAX_CHIPS)
            || !(0.0..=disk::MAX_CHIPS).contains(&self.stack)
            || !(self.line_probability > 0. && self.line_probability <= 1.)
            || (self.line.is_empty() && self.line_probability != 1.)
            || !self.target.is_finite()
            || self.target < 0.
            || !self.gap.is_finite()
            || self.gap < 0.
        {
            return false;
        }
        let mut paid = [0.; 2];
        let mut raises = 0;
        for (i, step) in self.line.iter().enumerate() {
            let p = i % 2;
            let a = step.action;
            if step.player != p || paid[1 - p] == self.stack && i > 0 {
                return false;
            }
            if a.kind == Kind::Check {
                if i != 0 || a.amount != 0. {
                    return false;
                }
            } else if !self.wager(a, paid[p], paid[1 - p], raises) {
                return false;
            }
            raises += usize::from(paid[1 - p] > paid[p]);
            paid[p] = a.amount;
        }

        let actor = usize::from(row.ip);
        let own = paid[actor];
        let other = paid[1 - actor];
        let price = other - own;
        if price > 0. && n < 2 {
            return false;
        }
        let values = self.choices.iter().map(|c| c.ev);
        let best = values.clone().fold(f32::NEG_INFINITY, f32::max);
        let slack = 1e-5 * (self.start_pot + self.stack);
        let mut sum = 0.;
        for (i, c) in self.choices.iter().enumerate() {
            let a = c.action;
            let legal = match (price > 0., i) {
                (false, 0) => a.kind == Kind::Check && a.amount == 0.,
                (true, 0) => a.kind == Kind::Fold && a.amount == own && (c.ev + own).abs() <= slack,
                (true, 1) => {
                    a.kind == Kind::Call && a.amount == own + price.min(self.stack - own) - own
                }
                _ => {
                    self.wager(a, own, other, raises)
                        && !self.choices[..i].iter().any(|prev| prev.action == a)
                }
            };
            if !legal
                || !(0.0..=1.).contains(&c.frequency)
                || !(-self.stack - slack..=self.start_pot + self.stack + slack).contains(&c.ev)
                || c.loss != best - c.ev
            {
                return false;
            }
            sum += c.frequency;
        }
        (sum - 1.).abs() <= n as f32 * 2. * f32::EPSILON
            && row.choice == move_with(&self.choices[self.chosen].action, self.chosen, chips).0
            && row.grade
                == Grade::from_values(values, self.chosen, self.gap <= f64::from(self.target))
    }

    fn wager(&self, a: Action, own: f32, other: f32, raises: usize) -> bool {
        let price = other - own;
        let behind = self.stack - own;
        if a.amount <= other
            || a.amount - own <= SAME
            || (price > 0. && (raises >= 2 || behind <= price + SAME || self.stack - other <= SAME))
        {
            return false;
        }
        match a.kind {
            Kind::AllIn => a.amount == own + behind,
            Kind::Bet => price == 0. && a.amount < self.stack,
            Kind::Raise => price > 0. && a.amount - other >= price - SAME && a.amount < self.stack,
            _ => false,
        }
    }
}
