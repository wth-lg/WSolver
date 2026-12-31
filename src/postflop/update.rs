//! Allocation-free operations on a single action-major decision.
//!
//! Column `a` begins at `a * width`, where width is the acting seat's
//! starting range length. Pass only the decision's own cells, excluding its
//! descendants. A forced decision can simply recurse with unchanged reach.
//!
//! Slice lengths are checked and mismatches panic. The traversal supplies
//! nonnegative, already masked reaches and finite inputs with intermediates
//! representable in f32. No data-dependent pruning or normalization by range size.

pub mod wop;

/// Full-width updates for round `t = 1..=T`. The compact trainer visits OOP
/// first, then IP against the updated OOP strategy. Each seat averages the
/// policy it played on its pass, weighted by its own reach. Regret matching
/// and average extraction fall back to uniform play on zero positive mass.
///
/// Write `n = t - 1`, `k = n^1.5 / (1 + n^1.5)` and `r = action EV - node EV`
/// including opponent and chance reach. The average multipliers below scale
/// the old sum before adding this round's contribution. Both arrays start
/// at zero. A measured best-response gain describes this average profile
/// in the configured game. It does not guarantee convergence or speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    /// Chop-compatible DCFR, α = 1.5, β = 0, γ = 3. Stock and both HS modes
    /// keep `1/(1+t^(-x))` of signed regret (α if positive, β otherwise)
    /// and `(t/(t+1))^γ` of the average sum.
    Stock,
    /// [HS-DCFR, Eq. 4](https://arxiv.org/html/2404.09097), initial γ = 15.
    Hs15,
    /// As [Self::Hs15] with initial γ = 30.
    Hs30,
    /// [CFR+](https://arxiv.org/abs/1407.5042), `max(R + r, 0)`.
    /// Scaling by `n/t` gives linear averaging with no delay.
    CfrPlus,
    /// [DCFR+, §§4, 5.2](https://arxiv.org/html/2404.13891v1),
    /// `max(k R + r, 0)` with average multiplier `(n/t)^4`.
    DcfrPlus,
    /// [DCFR](https://arxiv.org/abs/1809.04040), α = 1.5, β = 0, γ = 2.
    /// Add `r` to `k R` for positive regret or `R/2` otherwise. Scale
    /// the average by `(n/t)^2` ([indexing, Eqs. 2–3](https://arxiv.org/html/2404.09097)).
    Dcfr,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Regret<T> {
    Signed { positive: T, negative: T },
    Clipped(T),
}

/// Multipliers for prior state. Reuse the same coefficients for both seats.
#[derive(Clone, Copy, Debug)]
pub struct Discount {
    regret: Regret<f32>,
    pub(super) average: f32,
}

impl Schedule {
    /// Compute once per alternating round, numbered 1 through the planned
    /// horizon. Keep that horizon fixed even if training stops early.
    pub fn discount(self, round: u32, horizon: u32) -> Result<Discount, &'static str> {
        let (regret, average) = self.coefficients(round, horizon)?;
        let regret = match regret {
            Regret::Clipped(keep) => Regret::Clipped(keep as f32),
            Regret::Signed { positive, negative } => Regret::Signed {
                positive: positive as f32,
                negative: negative as f32,
            },
        };
        Ok(Discount {
            regret,
            average: average as f32,
        })
    }

    // Omaha uses the same recurrences at full f64 precision.
    pub(crate) fn coefficients(
        self,
        round: u32,
        horizon: u32,
    ) -> Result<(Regret<f64>, f64), &'static str> {
        if round == 0 || round > horizon {
            return Err("round must be between 1 and the planned horizon");
        }
        let t = f64::from(round);
        let n = t - 1.;
        let (alpha, beta, gamma) = match self {
            Self::CfrPlus => return Ok((Regret::Clipped(1.), n / t)),
            Self::DcfrPlus | Self::Dcfr => {
                let weight = n * n.sqrt();
                let positive = weight / (1. + weight);
                let square = (n / t).powi(2);
                return Ok(if matches!(self, Self::DcfrPlus) {
                    (Regret::Clipped(positive), square * square)
                } else {
                    (
                        Regret::Signed {
                            positive,
                            negative: 0.5,
                        },
                        square,
                    )
                });
            }
            Self::Stock => (1.5, 0., 3.),
            Self::Hs15 | Self::Hs30 => {
                let u = t / f64::from(horizon);
                let initial = if matches!(self, Self::Hs15) { 15. } else { 30. };
                (1. + 3. * u, -1. - 2. * u, initial - 5. * u)
            }
        };
        let keep = |exponent: f64| 1. / (1. + t.powf(-exponent));
        Ok((
            Regret::Signed {
                positive: keep(alpha),
                negative: keep(beta),
            },
            (t / (t + 1.)).powf(gamma),
        ))
    }
}

/// Choose a rule for compact Hold’em or exact heads-up Omaha. Compact
/// predictions allocate a third f32 array. Omaha reuses its action prices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Standard(Schedule),
    Predictive(Predictive),
}

/// Stable command-line key and display name for each update. The compact
/// benchmark, physical three-player solver and desktop share this order.
pub const METHODS: &[(Method, &str, &str)] = &[
    (Method::Standard(Schedule::Stock), "Stock", "stock"),
    (Method::Standard(Schedule::Hs15), "HS-15", "hs-15"),
    (Method::Standard(Schedule::Hs30), "HS-30", "hs-30"),
    (Method::Standard(Schedule::CfrPlus), "CFR+", "cfr-plus"),
    (Method::Standard(Schedule::DcfrPlus), "DCFR+", "dcfr-plus"),
    (Method::Standard(Schedule::Dcfr), "DCFR", "dcfr"),
    (
        Method::Predictive(Predictive::PcfrPlus),
        "PCFR+",
        "pcfr-plus",
    ),
    (
        Method::Predictive(Predictive::PdcfrPlus),
        "PDCFR+",
        "pdcfr-plus",
    ),
    (Method::Predictive(Predictive::Half), "Half", "half"),
];

impl Method {
    /// For compact Hold’em, convert the two-array payload from a layout or trainer
    /// to learned bytes for this rule. Predictors add one f32 per stored cell.
    pub fn learned_bytes(self, two_array_bytes: usize) -> Result<usize, &'static str> {
        if !two_array_bytes.is_multiple_of(size_of::<[f32; 2]>()) {
            return Err("expected complete regret and strategy cells");
        }
        match self {
            Self::Standard(_) => Ok(two_array_bytes),
            Self::Predictive(_) => two_array_bytes
                .checked_add(two_array_bytes / 2)
                .ok_or("compact learned storage overflows usize"),
        }
    }
}

impl From<Schedule> for Method {
    fn from(value: Schedule) -> Self {
        Self::Standard(value)
    }
}

impl From<Predictive> for Method {
    fn from(value: Predictive) -> Self {
        Self::Predictive(value)
    }
}

/// Local predictions for full-width training. At round `t`,
/// normalize positive predictions `P` with uniform fallback, then apply locks.
/// In alternating play IP sees OOP's new prediction. For `n = t - 1` completed rounds and local
/// counterfactual regret `r = action value - played node value`, update
/// three initially zero arrays on the acting seat's pass.
///
/// - Observed regret `R' = max(0, k(n) R + r)`.
/// - Next prediction `P' = max(0, k(t) R' + λ r)`.
/// - Strategy sum `S' = (n/t)^γ S + own_reach × played_policy`.
///
/// The signal repeats immediate regret at this decision. A sequence-form
/// loss prediction can instead use the current continuation policy.
/// Measurements use the average of played policies before each update.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Predictive {
    /// Local PCFR+ with k = 1, λ = 1 and quadratic averaging.
    PcfrPlus,
    /// Local PDCFR+ with k(s) = s^2.3 / (s^2.3 + 1), λ = 1 and γ = 5.
    /// See [Xu et al., Table 1 and HUNL settings](https://arxiv.org/html/2404.13891v2#S2.T1).
    PdcfrPlus,
    /// Experimental local half prediction with k = 1 and λ = 0.5.
    /// Retain PCFR+'s quadratic averaging to isolate the prediction weight.
    /// [Nguyen et al.](https://arxiv.org/html/2611.02521v1#A2.SS3) instead
    /// track uniform and HS30 averages after both updates. Their matrix-game
    /// result gives no rate guarantee for this poker variant.
    Half,
}

#[derive(Clone, Copy)]
pub(crate) struct Prediction<T = f32> {
    pub(crate) observed: T,
    pub(crate) next: T,
    pub(crate) lambda: T,
    pub(crate) average: T,
}

impl Predictive {
    pub(super) fn coefficients(self, round: u32) -> Prediction {
        let w = self.weights(round);
        Prediction {
            observed: w.observed as f32,
            next: w.next as f32,
            lambda: w.lambda as f32,
            average: w.average as f32,
        }
    }

    // Use the same round convention at both precisions. Only compact
    // training rounds the factors to f32 before multiplying the arrays.
    pub(crate) fn weights(self, round: u32) -> Prediction<f64> {
        let t = f64::from(round);
        let n = t - 1.;
        let keep = |s: f64| {
            let weight = s.powf(2.3);
            weight / (weight + 1.)
        };
        let (observed, next, lambda, gamma) = match self {
            Self::PcfrPlus => (1., 1., 1., 2),
            Self::PdcfrPlus => (keep(n), keep(t), 1., 5),
            Self::Half => (1., 1., 0.5, 2),
        };
        Prediction {
            observed,
            next,
            lambda,
            average: (n / t).powi(gamma),
        }
    }
}

impl Prediction {
    pub(super) fn update(
        self,
        [regret, prediction, sum]: [&mut [f32]; 3],
        own: &[f32],
        policy: &[f32],
        values: &[f32],
        node: &mut [f32],
    ) {
        mix(policy, values, node);
        let n = node.len();
        for start in (0..policy.len()).step_by(n) {
            let span = start..start + n;
            let r = &mut regret[span.clone()];
            let next = &mut prediction[span.clone()];
            let s = &mut sum[span.clone()];
            let p = &policy[span.clone()];
            let q = &values[span];
            for i in 0..n {
                let delta = q[i] - node[i];
                r[i] = (self.observed * r[i] + delta).max(0.);
                next[i] = (self.next * r[i] + self.lambda * delta).max(0.);
                s[i] = self.average * s[i] + own[i] * p[i];
            }
        }
    }
}

fn columns(width: usize, len: usize) -> usize {
    assert!(width > 0 && len > 0 && len.is_multiple_of(width));
    len / width
}

// Divide each weight directly. A reciprocal may overflow for tiny totals,
// and recovering the last action by subtraction can erase a rare action.
#[inline]
fn share(weight: f32, total: f32, uniform: f32) -> f32 {
    if total > 0. { weight / total } else { uniform }
}

/// Normalize positive regrets (current policy) or strategy sums (average)
/// per hand. Zero total selects uniformly. For one action the source may
/// be empty and the output is one column of ones.
pub fn policy(width: usize, source: &[f32], out: &mut [f32]) {
    normalize(width, source, out, None);
}

/// Write every action's child reach directly, e.g. at an opponent node.
/// The output has the same shape as [policy]. If only one child buffer
/// is available, use [policy] followed by [reach] on each column instead.
pub fn policy_reach(source: &[f32], parent: &[f32], out: &mut [f32]) {
    normalize(parent.len(), source, out, Some(parent));
}

// Specialize the two entry points so there is no optional reach test per hand.
#[inline(always)]
fn normalize(width: usize, source: &[f32], out: &mut [f32], parent: Option<&[f32]>) {
    let count = columns(width, out.len());
    assert!(source.len() == out.len() || (count == 1 && source.is_empty()));
    if count == 1 {
        if let Some(reach) = parent {
            out.copy_from_slice(reach);
        } else {
            out.fill(1.);
        }
        return;
    }
    let scale = |i| parent.map_or(1., |reach| reach[i]);
    let (a, rest) = source.split_at(width);
    let (x, others) = out.split_at_mut(width);
    match count {
        2 => {
            for i in 0..width {
                let p = a[i].max(0.);
                let q = rest[i].max(0.);
                let total = p + q;
                x[i] = scale(i) * share(p, total, 0.5);
                others[i] = scale(i) * share(q, total, 0.5);
            }
        }
        3 => {
            let (b, c) = rest.split_at(width);
            let (y, z) = others.split_at_mut(width);
            for i in 0..width {
                let p = a[i].max(0.);
                let q = b[i].max(0.);
                let r = c[i].max(0.);
                let total = p + q + r;
                x[i] = scale(i) * share(p, total, 1. / 3.);
                y[i] = scale(i) * share(q, total, 1. / 3.);
                z[i] = scale(i) * share(r, total, 1. / 3.);
            }
        }
        _ => {
            // Temporarily hold the totals in the first output column.
            let uniform = 1. / count as f32;
            for i in 0..width {
                x[i] = a[i].max(0.);
            }
            for row in rest.chunks_exact(width) {
                for i in 0..width {
                    x[i] += row[i].max(0.);
                }
            }
            for (src, dst) in rest.chunks_exact(width).zip(others.chunks_exact_mut(width)) {
                for i in 0..width {
                    dst[i] = scale(i) * share(src[i].max(0.), x[i], uniform);
                }
            }
            for i in 0..width {
                x[i] = scale(i) * share(a[i].max(0.), x[i], uniform);
            }
        }
    }
}

/// Scale the acting seat's reach by one policy column for a child visit.
pub fn reach(parent: &[f32], column: &[f32], child: &mut [f32]) {
    assert_eq!(parent.len(), child.len());
    assert_eq!(column.len(), child.len());
    for i in 0..child.len() {
        child[i] = parent[i] * column[i];
    }
}

/// Mix the acting seat's counterfactual action values into one value per
/// hand. At an opponent node, sum children already weighted via [reach].
pub fn mix(policy: &[f32], values: &[f32], node: &mut [f32]) {
    let n = node.len();
    let count = columns(n, values.len());
    assert_eq!(policy.len(), values.len());
    match count {
        2 => {
            for i in 0..n {
                node[i] = policy[i] * values[i] + policy[n + i] * values[n + i];
            }
        }
        3 => {
            for i in 0..n {
                node[i] = policy[i] * values[i]
                    + policy[n + i] * values[n + i]
                    + policy[2 * n + i] * values[2 * n + i];
            }
        }
        _ => {
            node.fill(0.);
            for (p, q) in policy.chunks_exact(n).zip(values.chunks_exact(n)) {
                for i in 0..n {
                    node[i] += p[i] * q[i];
                }
            }
        }
    }
}

impl Discount {
    /// On returning from all children, mix the policy used on descent and
    /// update only this actor. Values already include opponent and chance
    /// reach. Own reach weights the strategy increment alone. For a forced
    /// action pass empty regret and sum slices and one column of values.
    pub fn update(
        self,
        regret: &mut [f32],
        sum: &mut [f32],
        own: &[f32],
        policy: &[f32],
        values: &[f32],
        node: &mut [f32],
    ) {
        let n = node.len();
        assert_eq!(own.len(), n);
        assert_eq!(regret.len(), sum.len());
        if regret.is_empty() {
            assert!(n > 0 && (policy.is_empty() || policy.len() == n));
            node.copy_from_slice(values);
            return;
        }
        assert_eq!(regret.len(), policy.len());
        match self.regret {
            Regret::Clipped(keep) => mix_and_update(
                [regret, sum],
                own,
                policy,
                values,
                node,
                self.average,
                |old, delta| (keep * old + delta).max(0.),
            ),
            Regret::Signed { positive, negative } => mix_and_update(
                [regret, sum],
                own,
                policy,
                values,
                node,
                self.average,
                |old, delta| {
                    let keep = if old > 0. { positive } else { negative };
                    keep * old + delta
                },
            ),
        }
    }
}

// Choose the regret rule outside the loop so both rules can vectorize.
// For two and three choices, keep each hand's weighted value live while
// updating its columns. Use the same arithmetic and action order as mix().
fn mix_and_update(
    [regret, sum]: [&mut [f32]; 2],
    own: &[f32],
    policy: &[f32],
    values: &[f32],
    node: &mut [f32],
    average: f32,
    change: impl Fn(f32, f32) -> f32,
) {
    let n = node.len();
    if n != 0 && policy.len() == 2 * n {
        assert_eq!(values.len(), policy.len());
        let (r0, r1) = regret.split_at_mut(n);
        let (s0, s1) = sum.split_at_mut(n);
        let (p0, p1) = policy.split_at(n);
        let (q0, q1) = values.split_at(n);
        for i in 0..n {
            let value = p0[i] * q0[i] + p1[i] * q1[i];
            node[i] = value;
            r0[i] = change(r0[i], q0[i] - value);
            s0[i] = average * s0[i] + own[i] * p0[i];
            r1[i] = change(r1[i], q1[i] - value);
            s1[i] = average * s1[i] + own[i] * p1[i];
        }
        return;
    }
    if n != 0 && policy.len() == 3 * n {
        assert_eq!(values.len(), policy.len());
        let (r0, rest) = regret.split_at_mut(n);
        let (r1, r2) = rest.split_at_mut(n);
        let (s0, rest) = sum.split_at_mut(n);
        let (s1, s2) = rest.split_at_mut(n);
        let (p0, rest) = policy.split_at(n);
        let (p1, p2) = rest.split_at(n);
        let (q0, rest) = values.split_at(n);
        let (q1, q2) = rest.split_at(n);
        for i in 0..n {
            let value = p0[i] * q0[i] + p1[i] * q1[i] + p2[i] * q2[i];
            node[i] = value;
            r0[i] = change(r0[i], q0[i] - value);
            s0[i] = average * s0[i] + own[i] * p0[i];
            r1[i] = change(r1[i], q1[i] - value);
            s1[i] = average * s1[i] + own[i] * p1[i];
            r2[i] = change(r2[i], q2[i] - value);
            s2[i] = average * s2[i] + own[i] * p2[i];
        }
        return;
    }
    mix(policy, values, node);
    for start in (0..policy.len()).step_by(n) {
        let span = start..start + n;
        let r = &mut regret[span.clone()];
        let s = &mut sum[span.clone()];
        let p = &policy[span.clone()];
        let q = &values[span];
        for i in 0..n {
            r[i] = change(r[i], q[i] - node[i]);
            s[i] = average * s[i] + own[i] * p[i];
        }
    }
}

#[test]
fn unreachable_hands_still_learn_and_rare_actions_survive() {
    let mut regret = [-2., 1., 0., 1e-20];
    let mut sum = [8., 0., 16., 0.];
    let own = [0., 0.25];
    let mut p = [0.; 4];
    policy(2, &regret, &mut p);
    assert_eq!(p, [0.5, 1., 0.5, 1e-20]);
    let mut branch = [0.; 4];
    policy_reach(&regret, &own, &mut branch);
    assert_eq!(branch, [0., 0.25, 0., 2.5e-21]);

    let mut node = [0.; 2];
    Schedule::Stock.discount(1, 10).unwrap().update(
        &mut regret,
        &mut sum,
        &own,
        &p,
        &[-3., -1., 1., -1.],
        &mut node,
    );
    assert_eq!(node, [-1., -1.]);
    assert_eq!(regret, [-3., 0.5, 2., 5e-21]);
    assert_eq!(sum, [1., 0.25, 2., 2.5e-21]);
}

#[test]
fn second_round_discounts_the_first_policy_and_clips_only_plus() {
    for (schedule, expected, first_weight) in [
        (Schedule::CfrPlus, [2., 0.5], 0.5),
        (Schedule::DcfrPlus, [1., 0.5], 0.0625),
        (Schedule::Dcfr, [1., -0.5], 0.25),
    ] {
        let (mut regret, mut sum, mut played) = ([0.; 2], [0.; 2], [0.; 2]);
        for (t, values) in [(1, [2., -2.]), (2, [0., 0.5])] {
            policy(1, &regret, &mut played);
            schedule.discount(t, 2).unwrap().update(
                &mut regret,
                &mut sum,
                &[1.],
                &played,
                &values,
                &mut [0.],
            );
        }
        assert_eq!(regret, expected);
        assert_eq!(sum, [1. + first_weight / 2., first_weight / 2.]);
    }
}

#[test]
fn prediction_never_replaces_observed_regret() {
    let mut regret = [0.; 2];
    let mut prediction = [0.; 2];
    let mut sum = [0.; 2];
    for (t, values) in [(1, [0., 4.]), (2, [3., 2.])] {
        let mut played = [0.; 2];
        policy(1, &prediction, &mut played);
        Predictive::PdcfrPlus.coefficients(t).update(
            [&mut regret, &mut prediction, &mut sum],
            &[0.25],
            &played,
            &values,
            &mut [0.],
        );
    }
    // Round one leaves R = [0, 2] and P = [0, 3]. Round two plays the
    // second action, halves R and observes [1, 0] before forecasting again.
    let power = 2_f64.powf(2.3);
    let k = (power / (power + 1.)) as f32;
    assert_eq!(regret, [1., 1.]);
    assert_eq!(prediction, [k + 1., k]);
    assert_eq!(sum, [0.125 / 32., 0.125 / 32. + 0.25]);
}
