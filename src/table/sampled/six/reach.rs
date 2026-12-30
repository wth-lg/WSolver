//! Frozen action probabilities for one path through the opening tree.
use super::{CLASSES, Decision, SEATS};
use crate::table::deals::sample::Sampler;
use chop_solver::equity::COMBOS;

#[derive(Clone)]
pub(super) struct Reach(pub [[f64; CLASSES]; SEATS]);

impl Reach {
    pub fn new<'a>(prefix: impl Iterator<Item = (&'a Decision, usize)>) -> Self {
        let mut action = [[1.; CLASSES]; SEATS];
        for (d, a) in prefix {
            for (x, c) in action[d.actor].iter_mut().zip(&d.classes) {
                *x *= c.strategy()[a];
            }
        }
        Self(action)
    }

    // Blend with uniform private hands before rounding. Average over all
    // physical hands since classes have different numbers of combinations.
    pub fn blend(&mut self, classes: &[u8; COMBOS], seat: usize, uniform: f64) {
        let row = &mut self.0[seat];
        let mean = classes.iter().map(|&i| row[i as usize]).sum::<f64>() / COMBOS as f64;
        for r in row {
            *r = (1. - uniform) * *r + uniform * mean;
        }
    }

    pub fn correct(&mut self, tickets: &[[f32; CLASSES]; SEATS]) {
        for (x, q) in self.0.iter_mut().flatten().zip(tickets.iter().flatten()) {
            *x /= f64::from(*q);
        }
    }

    // Sampling tickets stay strictly positive even at zero target reach.
    // The caller corrects with the original probabilities and these exact
    // ticket weights, including the hands of players who folded.
    pub fn tickets(
        &self,
        classes: &[u8; COMBOS],
        sampler: &mut Sampler,
    ) -> Result<[[f32; CLASSES]; SEATS], String> {
        const UNIT: f64 = (1 << 24) as f64;
        let weights = self
            .0
            .map(|row| row.map(|v| ((v * UNIT).ceil().max(1.) / UNIT) as f32));
        sampler.reweight(|seat, id| weights[seat][classes[id as usize] as usize])?;
        Ok(weights)
    }
}
