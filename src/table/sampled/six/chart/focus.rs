use super::{CLASSES, Profile, SEATS, Sampler, Walk};
use chop_solver::equity::COMBOS;

// For one legal tuple let p be the product of all prefix action
// probabilities and q the product of the ticket weights for its hands.
// We sample with probability q / prod(Q_i), where Q_i is the sum for
// that seat. A collision contributes zero. Conditional prices are ratios
// of sums with weight p/q. For the original probability of the line,
// multiply the mean over *attempts* by prod(Q_i) / (# legal tuples).
pub(super) struct Focus {
    weights: [[f32; CLASSES]; SEATS],
    pub scale: f64,
}

impl Focus {
    pub fn new(
        p: &Profile,
        walk: &Walk,
        sampler: &mut Sampler,
        balance: Option<usize>,
    ) -> Result<Self, String> {
        let mut action = [[1.; CLASSES]; SEATS];
        for &(i, a) in &walk.prefix {
            let d = &p.decisions[i];
            for (x, c) in action[d.actor].iter_mut().zip(&d.classes) {
                *x *= c.strategy()[a];
            }
        }
        // Give the actor's unlikely hands a chance to appear. With nonzero
        // total reach, normalization before rounding gives a 50:50 mixture
        // of the focused and uniform proposals. Average over physical hands,
        // since the 169 classes have different numbers of suit combinations.
        if let Some(actor) = balance {
            let row = &mut action[actor];
            let mean = p.classes.iter().map(|&i| row[i as usize]).sum::<f64>() / COMBOS as f64;
            for r in row {
                *r = 0.5 * (*r + mean);
            }
        }
        // Round upward to positive dyadic tickets. The target still uses
        // the original reach. Its ratio to these tickets is at most two
        // for the balanced seat and at most one for all other seats.
        const UNIT: f64 = (1 << 24) as f64;
        let weights = action.map(|row| row.map(|v| ((v * UNIT).ceil().max(1.) / UNIT) as f32));
        sampler.reweight(|seat, id| weights[seat][p.classes[id as usize] as usize])?;
        let mut scale = 1.;
        for (i, r) in sampler.ranges().iter().enumerate() {
            debug_assert_eq!(r.len(), COMBOS);
            let total = r.iter().map(|&(_, w)| f64::from(w)).sum::<f64>();
            let n = 52 - 2 * i;
            scale *= total / (n * (n - 1) / 2) as f64;
        }
        Ok(Self { weights, scale })
    }
    pub fn correct(&self, hands: [usize; SEATS], prefix: f64) -> f64 {
        let q: f64 = self
            .weights
            .iter()
            .zip(hands)
            .map(|(w, h)| f64::from(w[h]))
            .product();
        prefix / q
    }
}
