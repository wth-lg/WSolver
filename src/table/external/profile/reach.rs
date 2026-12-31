use super::{Action, CLASSES, Decision, Profile};

/// Evidence for one earlier move, before removing other players' cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub seat: usize,
    pub action: Action,
    /// How many starting classes at this decision had no observations.
    pub unseen: usize,
    /// Fraction of this seat's remaining weight for this move that came
    /// from a uniform fallback. Applies to this move alone.
    pub fallback: f64,
    /// Fraction coming from rows updated in fewer than eight batches,
    /// including fallback. This is a coverage warning, not a precision bound.
    pub thin: f64,
}

/// Per-combination likelihood of each seat's preceding actions. Folded
/// hands are still in the deck model. Remove collisions jointly when
/// combining seats. These likelihoods are not posterior probabilities.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub(super) weights: Vec<[f64; CLASSES]>,
    steps: Vec<Step>,
}

impl Reach {
    pub(super) fn push(&mut self, d: &Decision, action: Action) -> Result<Step, &'static str> {
        let seat = d.actor;
        let mut projected = self.weights[seat];
        let a = d
            .actions
            .iter()
            .position(|&x| x == action)
            .ok_or("Select one of the available preflop actions.")?;
        let mut sum = 0.;
        let mut unseen = 0;
        let mut thin = 0.;
        let mut missing = 0.;
        for (h, (weight, row)) in projected.iter_mut().zip(&d.classes).enumerate() {
            *weight *= row.strategy().map_or(1. / d.actions.len() as f64, |w| w[a]);
            let count = match (h / 13).cmp(&(h % 13)) {
                std::cmp::Ordering::Less => 4.,
                std::cmp::Ordering::Equal => 6.,
                std::cmp::Ordering::Greater => 12.,
            };
            let mass = *weight * count;
            sum += mass;
            if row.updates < 8 {
                thin += mass;
            }
            if row.strategy().is_none() {
                missing += mass;
                unseen += 1;
            }
        }
        if !sum.is_normal() {
            return Err("This action removes the entire range.");
        }
        self.weights[seat] = projected;
        let step = Step {
            seat,
            action,
            unseen,
            fallback: missing / sum,
            thin: thin / sum,
        };
        self.steps.push(step);
        Ok(step)
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// One weight per physical combination in the given class.
    pub fn weights(&self, seat: usize) -> Option<&[f64; CLASSES]> {
        self.weights.get(seat)
    }

    pub(super) fn empty(seats: usize) -> Self {
        Self {
            weights: vec![[1.; CLASSES]; seats],
            steps: Vec::new(),
        }
    }
}

impl Profile {
    /// Freeze an observed sequence, retaining the policy used to weight
    /// all earlier hands. An unvisited row has always played uniformly.
    /// Record its contribution explicitly, even when no advice is shown.
    pub fn reach(&self, line: &[Action]) -> Result<Reach, &'static str> {
        let mut result = self.fixed.clone();
        for (i, &action) in line.iter().enumerate() {
            let d = self.decision(&line[..i])?;
            result.push(&d, action)?;
        }
        self.decision(line)?;
        Ok(result)
    }
}

impl Profile {
    pub(in crate::table::external) fn finish(
        &self,
        line: &[Action],
    ) -> Result<Reach, &'static str> {
        let (&last, earlier) = line.split_last().ok_or("Choose the last preflop action.")?;
        let mut reach = self.reach(earlier)?;
        reach.push(&self.decision(earlier)?, last)?;
        Ok(reach)
    }
}
