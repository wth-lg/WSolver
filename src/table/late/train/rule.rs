//! [Linear and discounted CFR](https://arxiv.org/abs/1809.04040) and
//! the [discounted CFR+ settings](https://arxiv.org/abs/2404.13891).
//! Each rule uses the same simultaneous, chance-sampled traversal.

use Rule::*;

/// One regret and realization weighting scheme for the whole training run.
/// All batch indices start at one. Clipping happens once per batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub(super) fn clips(self) -> bool {
        matches!(self, Plus | LinearPlus | DiscountPlus)
    }

    pub(super) fn weight(self, t: u32) -> f64 {
        match self {
            Linear | LinearPlus => f64::from(t),
            _ => 1.,
        }
    }

    // Sum of i^gamma for i=1..t. The final normalization cancels the
    // common factor of the recursive discounted realization average.
    pub(super) fn mass(self, t: u32) -> f64 {
        let n = f64::from(t);
        match self {
            Classic => n,
            Discount => n * (n + 1.) * (2. * n + 1.) / 6.,
            DiscountPlus => n * (n + 1.) * (2. * n + 1.) * (3. * n * n + 3. * n - 1.) / 30.,
            _ => n * (n + 1.) * 0.5,
        }
    }

    pub(super) fn prefix_len(self, batches: u32) -> usize {
        match self {
            Discount | DiscountPlus => batches as usize + 1,
            _ => 0,
        }
    }
}

// Before adding batch t, multiply positive regrets from batch t-1 by
// (t-1)^alpha / (1 + (t-1)^alpha). Across idle batches this scales all
// positive regrets equally and keeps the local policy constant.
pub(super) fn discounts(len: usize) -> Vec<f64> {
    let mut prefix = vec![1.; len];
    for t in 2..len {
        let n = (t - 1) as f64;
        let power = n * n.sqrt();
        prefix[t] = prefix[t - 1] * (power / (power + 1.));
    }
    prefix
}

pub(super) fn discount(regret: &mut [f64; 3], prefix: &[f64], last: u32, t: u32) {
    if prefix.is_empty() || last == 0 {
        return;
    }
    let positive = prefix[t as usize] / prefix[last as usize];
    let negative = 0.5_f64.powi((t - last) as i32);
    for r in regret {
        *r *= if *r >= 0. { positive } else { negative };
    }
}
