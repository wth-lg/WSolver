//! Warm-started Optimistic Predictive CFR (WOP-CFR) for long experiments.
//!
//! [Li et al., Listings 1 and 5](https://arxiv.org/html/2602.16928v3).
//! We use Compact's alternating passes and full chance traversal. The paper's
//! iteration index is zero-based. Here round `t` is index + 1.

/// The first played policy included in the average.
pub const FIRST_AVERAGE: u32 = 501;

/// Coefficients shared by all decisions in one round.
#[derive(Clone, Copy, Debug)]
pub struct Round {
    positive: f32,
    negative: f32,
    optimism: f32,
    pub(in crate::postflop) weight: Option<f32>,
}

impl Round {
    /// Use one-based rounds within Compact's supported budget.
    pub fn new(round: u32) -> Result<Self, &'static str> {
        if !(1..=100_000).contains(&round) {
            return Err("Choose a WOP-CFR round from 1 to 100,000.");
        }
        let t = f64::from(round);
        let k = t * t.sqrt();
        Ok(Self {
            positive: (k / (k + 1.)) as f32,
            negative: (1. / (1. + t.powf(0.1))) as f32,
            optimism: (100. / (100. + (t - 1.))) as f32,
            weight: (round >= FIRST_AVERAGE).then_some((t * t) as f32),
        })
    }

    #[inline]
    fn discount(self, regret: f32) -> f32 {
        regret
            * if regret >= 0. {
                self.positive
            } else {
                self.negative
            }
    }

    /// Start with zero signed regrets, predictions and strategy sums.
    /// Normalize predictions with [super::policy] before playing. On this
    /// pass use the played policy to mix counterfactual action values and
    /// accumulate the average. `own` is the acting seat's reach at the node.
    ///
    /// The predictor sees *updated* signed regret, so its sign test can
    /// differ from the accumulator's. Keep the projection unnormalized
    /// until the next visit. After the delay, store the sum of strategies
    /// weighted by own reach and t² directly. At unit reach this is less
    /// than 3.34e14 over 100,000 rounds. Rescaling every round would
    /// introduce another 99,499 f32 roundings of prior contributions.
    /// Extract with [super::policy] only after at least 501 rounds.
    pub fn update(
        self,
        arrays: [&mut [f32]; 3],
        own: &[f32],
        policy: &[f32],
        values: &[f32],
        node: &mut [f32],
    ) {
        self.update_with_average(arrays, own, policy, policy, values, node)
    }

    // A constrained opening computes regret against the recommendation
    // but averages the strategy actually played, with the same delay and t².
    pub(in crate::postflop) fn update_with_average(
        self,
        [regret, prediction, sum]: [&mut [f32]; 3],
        own: &[f32],
        policy: &[f32],
        played: &[f32],
        values: &[f32],
        node: &mut [f32],
    ) {
        debug_assert_eq!(played.len(), policy.len());
        let n = node.len();
        assert_eq!(own.len(), n);
        assert_eq!(regret.len(), policy.len());
        assert_eq!(prediction.len(), policy.len());
        assert_eq!(sum.len(), policy.len());
        super::mix(policy, values, node);
        for start in (0..policy.len()).step_by(n) {
            let span = start..start + n;
            let r = &mut regret[span.clone()];
            let next = &mut prediction[span.clone()];
            let q = &values[span.clone()];
            for i in 0..n {
                let delta = q[i] - node[i];
                r[i] = self.discount(r[i]) + delta;
                let z = (self.discount(r[i]) + self.optimism * delta).max(0.);
                next[i] = z * z.sqrt();
            }
            if let Some(weight) = self.weight {
                let s = &mut sum[span.clone()];
                let p = &played[span];
                for i in 0..n {
                    s[i] += weight * own[i] * p[i];
                }
            }
        }
    }
}
