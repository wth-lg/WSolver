//! A measured comparison of fold and call on one fixed preflop line.
//! Support thresholds control which prices are shown. They do not test
//! equilibrium quality or imply that one action is significantly better.

use super::{Action, Chart, Combo, Conditional, Row};

impl Row {
    /// Require support for this exact hand in the training sample and
    /// independent pricing sample, without untrained play along either path.
    pub fn supported_price(&self) -> Option<&Conditional> {
        if self.combos != 1 {
            return None;
        }
        self.supported()
    }

    pub(in crate::table::sampled) fn supported(&self) -> Option<&Conditional> {
        let v = self.conditional.as_ref()?;
        (self.trained == self.combos
            && self.training.reached > 0
            && self.training.counterfactual >= 30
            && self.weight.is_finite()
            && self.weight > 0.
            && self.reached >= 30
            && v.effective_samples.is_finite()
            && v.effective_samples >= 30.
            && v.prefix_fallback == 0
            && v.actor_fallback == 0
            && v.suffix_fallback == 0)
            .then_some(v)
    }
}

fn eligible(hand: &Combo) -> bool {
    let Some(v) = hand.row.supported_price() else {
        return false;
    };
    valid_pair(v)
}

fn valid_pair(v: &Conditional) -> bool {
    v.mix
        .as_ref()
        .is_some_and(|m| m.len() == 2 && m.iter().all(|p| (0.0..=1.).contains(p)))
        && v.values.len() == 2
        && v.values.iter().all(|e| e.ticks.is_finite())
        && v.difference(1, 0).is_some_and(|d| {
            d.ticks.is_finite() && d.standard_error.is_some_and(|s| s.is_finite() && s >= 0.)
        })
}

/// A subset of the physical hands reaching this chart. All draws use the
/// same pricing deals. Retrying a hand provides no additional evidence.
pub struct Calls<'a> {
    chart: &'a Chart,
    count: usize,
    weight: f64,
}

impl Chart {
    /// Call and fold over a complete starting class. The paired moments
    /// come from the original weighted deals. This is a class average,
    /// applicable to any individual member only under suit symmetry.
    /// Suit-specific practice still needs its own [Row::supported_price].
    pub fn class_call(&self, index: usize) -> Option<&Conditional> {
        if self.actions != [Action::Fold, Action::Call] {
            return None;
        }
        let row = self.classes.get(index)?;
        let size = match (index / 13).cmp(&(index % 13)) {
            std::cmp::Ordering::Less => 4,
            std::cmp::Ordering::Equal => 6,
            std::cmp::Ordering::Greater => 12,
        };
        if row.combos != size {
            return None;
        }
        row.supported().filter(|q| valid_pair(q))
    }

    /// Available only on a fold-or-call decision. None also covers cases
    /// where no exact hand has sufficient measured support.
    pub fn calls(&self) -> Option<Calls<'_>> {
        if self.actions != [Action::Fold, Action::Call]
            || self.total.weight <= 0.
            || !self.total.weight.is_finite()
        {
            return None;
        }
        let mut count = 0;
        let mut weight = 0.;
        for h in self.combos.iter().filter(|h| eligible(h)) {
            count += 1;
            weight += h.row.weight;
        }
        (weight > 0. && weight.is_finite()).then_some(Calls {
            chart: self,
            count,
            weight,
        })
    }
}

impl<'a> Calls<'a> {
    pub fn count(&self) -> usize {
        self.count
    }

    /// Fraction of the whole line's measured reach retained before drawing.
    pub fn share(&self) -> f64 {
        (self.weight / self.chart.total.weight).min(1.)
    }

    /// Use a uniform quantile in [0, 1). Weights include every earlier
    /// action and card removal across all seats.
    pub fn draw(&self, unit: f64) -> Option<&'a Combo> {
        if !(0.0..1.).contains(&unit) {
            return None;
        }
        let target = unit * self.weight;
        let mut end = 0.;
        let mut last = None;
        for h in self.chart.combos.iter().filter(|h| eligible(h)) {
            last = Some(h);
            end += h.row.weight;
            if target < end {
                break;
            }
        }
        last
    }
}
