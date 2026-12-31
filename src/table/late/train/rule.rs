//! [Linear and discounted CFR](https://arxiv.org/abs/1809.04040) and
//! the [discounted CFR+ settings](https://arxiv.org/abs/2404.13891).
//! Each rule uses the same simultaneous, chance-sampled traversal.

use Rule::*;

/// One regret and realization weighting scheme for the whole training run.
/// All batch indices start at one. Clipping happens once per batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Rule {
    /// Weight regret and realization by the batch index. Used by [super::train].
    Linear,
    /// Equal weight for all batches, without clipping.
    Classic,
    /// CFR+ style positive regret matching and a linear average, with no delay.
    Plus,
    /// Linear weighting on both sums, with cumulative regrets clipped to zero.
    LinearPlus,
    /// DCFR with alpha 1.5, beta 0 and gamma 2.
    Discount,
    /// DCFR+ with alpha 1.5 and gamma 4.
    DiscountPlus,
}

impl Rule {
    pub(in crate::table) fn clips(self) -> bool {
        matches!(self, Plus | LinearPlus | DiscountPlus)
    }

    pub(in crate::table) fn weight(self, t: u32) -> f64 {
        match self {
            Linear | LinearPlus => f64::from(t),
            _ => 1.,
        }
    }

    pub(in crate::table) fn average_weight(self, t: u32) -> f64 {
        let n = f64::from(t);
        match self {
            Classic => 1.,
            Discount => n * n,
            DiscountPlus => (n * n) * (n * n),
            _ => n,
        }
    }

    // Retain a fraction of the accumulated regret before the next
    // frozen profile. For CFR+ variants this also clips losses to zero.
    pub(in crate::table) fn factors(self, t: u32) -> Option<(f64, f64)> {
        let negative = if self.clips() { 0. } else { 0.5 };
        match self {
            Discount | DiscountPlus => Some((positive_discount(f64::from(t)), negative)),
            Plus | LinearPlus => Some((1., 0.)),
            _ => None,
        }
    }

    // Sum of i^gamma for i=1..t. The final normalization cancels the
    // common factor of the recursive discounted realization average.
    pub(in crate::table) fn mass(self, t: u32) -> f64 {
        let n = f64::from(t);
        match self {
            Classic => n,
            Discount => n * (n + 1.) * (2. * n + 1.) / 6.,
            DiscountPlus => n * (n + 1.) * (2. * n + 1.) * (3. * n * n + 3. * n - 1.) / 30.,
            _ => n * (n + 1.) * 0.5,
        }
    }

    pub(in crate::table) fn prefix_len(self, batches: u32) -> usize {
        match self {
            Discount | DiscountPlus => batches as usize + 1,
            _ => 0,
        }
    }
}

fn positive_discount(n: f64) -> f64 {
    let power = n * n.sqrt();
    power / (power + 1.)
}

impl Rule {
    // Before adding batch t, multiply positive regrets from batch t-1 by
    // (t-1)^alpha / (1 + (t-1)^alpha). Across idle batches this scales all
    // positive regrets equally and keeps the local policy constant.
    pub(in crate::table) fn discounts(self, batches: u32) -> Vec<f64> {
        let len = self.prefix_len(batches);
        let mut prefix = vec![1.; len];
        for t in 2..len {
            let n = (t - 1) as f64;
            prefix[t] = prefix[t - 1] * positive_discount(n);
        }
        prefix
    }

    // The caller clips once after combining the entire next batch.
    pub(in crate::table) fn discount(regret: &mut [f64], prefix: &[f64], last: u32, t: u32) {
        if prefix.is_empty() || last == 0 {
            return;
        }
        let positive = prefix[t as usize] / prefix[last as usize];
        let negative = 0.5_f64.powi((t - last) as i32);
        for r in regret {
            *r *= if *r >= 0. { positive } else { negative };
        }
    }
}
