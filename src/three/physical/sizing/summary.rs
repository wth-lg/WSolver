use super::{Comparison, Trial};
use crate::three::physical::Stop;

#[derive(Debug, Clone, Copy)]
pub struct Difference {
    /// New minus reference, from the start of the game, in ticks.
    pub from_start: [f64; 3],
    /// Change for the acting seat conditional on reaching this decision in
    /// each game. The distribution of cards at this point can change.
    pub conditional: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// At least one strategy never plays the line.
    Unplayed,
    /// At least one solve ended without meeting a positive target.
    OffTarget,
    /// There is no runner-up, for example when removing every bet.
    Single,
    /// The two highest measured values differ by at most the threshold.
    Close,
    /// Index into Comparison::rows for the highest measured return.
    Ahead(usize),
}

#[derive(Debug)]
pub struct Ranking {
    /// Indices into Comparison::rows, sorted by the acting seat's
    /// whole-game value, highest first. Equal values retain input order.
    pub order: Vec<usize>,
    pub outcome: Outcome,
    /// Difference between first and second, in ticks.
    pub lead: Option<f64>,
    /// Largest unilateral gain in any solve, including the reference.
    pub largest_gain: f64,
    /// Greater of the requested margin and the largest observed gain.
    pub threshold: f64,
}

impl Comparison {
    pub fn difference(&self, index: usize) -> Option<Difference> {
        let t = self.rows.get(index)?;
        let a = &self.reference;
        Some(Difference {
            from_start: std::array::from_fn(|i| t.kept.values[i].policy - a.kept.values[i].policy),
            conditional: t.conditional.zip(a.conditional).map(|(b, a)| b - a),
        })
    }

    /// Rank only the alternatives of the chosen size. Compare the gap
    /// with both a caller-supplied minimum in ticks and the largest gain
    /// still available in any game. This is a practical reporting rule.
    /// In three-player games a best-response gain does not bound the
    /// error in a player's equilibrium value.
    pub fn rank(&self, minimum: f64) -> Result<Ranking, &'static str> {
        if !minimum.is_finite() || minimum < 0. {
            return Err("use a finite nonnegative comparison margin");
        }
        let first = self.rows.first().ok_or("no alternatives to compare")?;
        if self.seat >= 3 || self.rows.iter().any(|t| t.sizes.len() != first.sizes.len()) {
            return Err("compare equal numbers of sizes for a single player");
        }
        let value = |i: usize| self.rows[i].kept.values[self.seat].policy;
        let mut order = (0..self.rows.len()).collect::<Vec<_>>();
        order.sort_by(|&a, &b| value(b).total_cmp(&value(a)));
        let lead = order.get(1).map(|&i| value(order[0]) - value(i));
        let mut all = std::iter::once(&self.reference).chain(&self.rows);
        let largest_gain = all.clone().map(Trial::largest_gain).fold(0., f64::max);
        let threshold = minimum.max(largest_gain);
        let outcome = if all.clone().any(|r| r.conditional.is_none()) {
            Outcome::Unplayed
        } else if all.any(|r| r.stop != Stop::Target) {
            Outcome::OffTarget
        } else if let Some(amount) = lead {
            if amount > threshold {
                Outcome::Ahead(order[0])
            } else {
                Outcome::Close
            }
        } else {
            Outcome::Single
        };
        Ok(Ranking {
            order,
            outcome,
            lead,
            largest_gain,
            threshold,
        })
    }
}
