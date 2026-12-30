use super::super::{Decision, reach::Reach};
use super::{CLASSES, SEATS, Sampler};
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
    pub fn new<'a>(
        classes: &[u8; COMBOS],
        prefix: impl Iterator<Item = (&'a Decision, usize)>,
        sampler: &mut Sampler,
        balance: Option<usize>,
    ) -> Result<Self, String> {
        let mut proposal = Reach::new(prefix);
        if let Some(actor) = balance {
            proposal.blend(classes, actor, 0.5);
        }
        let weights = proposal.tickets(classes, sampler)?;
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
