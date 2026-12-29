//! A frequency across deals lets each hand use a different strategy.
mod mirror;
mod opening;
pub use mirror::Mirror;
pub use opening::Opening;

/// Update at the constrained root. The rest of the tree keeps the
/// selected CFR method, as does the averaging schedule at the root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Update {
    /// Project the selected method's recommendation and correct its feedback.
    #[default]
    Regret,
    /// Use [Mirror] at this decision. Experimental.
    Mirror,
}

/// Move an action-major policy to the nearest one that plays `action` at
/// `target` across the range. The distance is squared Euclidean distance
/// weighted by deal mass. Rates are fractions in [0, 1]. Each entry of
/// `weights` is the mass of legal deals for one hand, including blockers.
/// Impossible hands are left alone. Each column contains all hands in order.
///
/// This is a projection step for constrained training. Projecting an existing
/// solution once does not account for either player's further adjustments.
///
/// ```
/// use wsolver::postflop::frequency::project;
/// // Two actions and two hands. The second hand is dealt three times as often.
/// let mut plays = [0.25, 0.75, 0.75, 0.25];
/// project(&[1., 3.], 1, 0.5, &mut plays)?;
/// assert_eq!(plays, [0.125, 0.625, 0.875, 0.375]);
/// # Ok::<(), &'static str>(())
/// ```
pub fn project(
    weights: &[f64],
    action: usize,
    target: f64,
    plays: &mut [f32],
) -> Result<(), &'static str> {
    project_inner::<false>(weights, action, target, plays)
}

/// Project action scores onto the same set as [project]. For instance,
/// a gradient step can leave the probability simplex before the next play.
/// Each input must be finite and within `[-512, 512]`. Impossible hands
/// retain their input scores. Initialize those rows to a valid policy if
/// they will be displayed.
///
/// Scores use action-major order. For a given hand, adding the same value
/// to every action leaves the result unchanged. Center the action values
/// and choose a bounded step before calling this routine.
///
/// ```
/// use wsolver::postflop::frequency::project_scores;
/// let mut scores = [-5., 1., 7., -2.];
/// project_scores(&[1., 3.], 1, 0.25, &mut scores)?;
/// assert_eq!(scores, [0., 1., 1., 0.]);
/// # Ok::<(), &'static str>(())
/// ```
pub fn project_scores(
    weights: &[f64],
    action: usize,
    target: f64,
    scores: &mut [f32],
) -> Result<(), &'static str> {
    project_inner::<true>(weights, action, target, scores)
}

fn project_inner<const SCORES: bool>(
    weights: &[f64],
    action: usize,
    target: f64,
    plays: &mut [f32],
) -> Result<(), &'static str> {
    let n = weights.len();
    if n == 0 || !plays.len().is_multiple_of(n) {
        return Err("supply one complete column per action");
    }
    let actions = plays.len() / n;
    if actions < 2 || action >= actions {
        return Err("choose an action at a decision with at least two moves");
    }
    if !(0.0..=1.0).contains(&target) {
        return Err("expected a target between zero and one");
    }
    let total: f64 = weights.iter().sum();
    if total <= 0. || !total.is_finite() || weights.iter().any(|&w| w < 0.) {
        return Err("expected nonnegative deal weights with a finite positive total");
    }
    // Convert once to units where a small mass times a fractional play
    // won't underflow. The reciprocal itself can overflow for subnormals.
    let scale = total.recip().min(f64::MAX);
    let total = total * scale;
    // Moving the selected column past every other score by at least
    // one forces the endpoint, even for an input outside the simplex.
    let bound = if SCORES {
        let mut magnitude = 0.0_f32;
        for &p in plays.iter() {
            if !(-512.0..=512.0).contains(&p) {
                return Err("expected finite opening scores from -512 to 512");
            }
            magnitude = magnitude.max(p.abs());
        }
        1. + 2. * f64::from(magnitude)
    } else {
        for i in 0..n {
            let mut sum = 0.;
            for column in plays.chunks_exact(n) {
                let p = column[i];
                if !(0.0..=1.0).contains(&p) {
                    return Err("invalid action probability");
                }
                sum += f64::from(p);
            }
            if (sum - 1.).abs() > 1e-5 {
                return Err("each hand's probabilities must sum to one");
            }
        }

        2.
    };
    // The same weights occur in the distance and the constraint. A single
    // multiplier shifts this action for every live hand before projecting
    // each row onto its probability simplex.
    if actions == 2 {
        let (a, b) = plays.split_at_mut(n);
        let (selected, other) = if action == 0 { (a, b) } else { (b, a) };
        let start = |i: usize| (1. + f64::from(selected[i]) - f64::from(other[i])) * 0.5;
        let offset = shift(target, bound, |delta| {
            let mut sum = 0.;
            let mut slope = 0.;
            for (i, &w) in weights.iter().enumerate() {
                let w = w * scale;
                let p = start(i) + delta;
                sum += w * p.clamp(0., 1.);
                if 0. < p && p < 1. {
                    slope += w;
                }
            }
            (sum / total, slope / total)
        });
        for (i, &w) in weights.iter().enumerate() {
            if w > 0. {
                let p = ((1. + f64::from(selected[i]) - f64::from(other[i])) * 0.5 + offset)
                    .clamp(0., 1.);
                selected[i] = p as f32;
                other[i] = (1. - p) as f32;
            }
        }
    } else {
        let offset = shift(target, bound, |delta| {
            let mut sum = 0.;
            let mut slope = 0.;
            for (i, &w) in weights.iter().enumerate() {
                let w = w * scale;
                let (cut, active) = threshold(plays, n, i, action, delta);
                let p = f64::from(plays[action * n + i]) + delta - cut;
                sum += w * p.clamp(0., 1.);
                if p > 0. {
                    slope += w * (1. - 1. / active as f64);
                }
            }
            (sum / total, slope / total)
        });
        for (i, &w) in weights.iter().enumerate() {
            if w > 0. {
                let (cut, _) = threshold(plays, n, i, action, offset);
                for (a, column) in plays.chunks_exact_mut(n).enumerate() {
                    let delta = if a == action { offset } else { 0. };
                    column[i] = (f64::from(column[i]) + delta - cut).clamp(0., 1.) as f32;
                }
            }
        }
    }
    Ok(())
}

// Each hand contributes a piecewise linear rate. Take the exact step on
// the current segment when possible. Bisect at plateaus or overshoots.
fn shift(target: f64, bound: f64, rate: impl Fn(f64) -> (f64, f64)) -> f64 {
    let (mut lo, mut hi) = (-bound, bound);
    if target == 0. {
        return lo;
    }
    if target == 1. {
        return hi;
    }
    let mut x = 0.;
    // Reserve at least 48 halvings if the active set keeps changing.
    for step in 0..60 {
        let (value, slope) = rate(x);
        let error = target - value;
        if error.abs() < 1e-13 {
            return x;
        }
        if error < 0. {
            hi = x;
        } else {
            lo = x;
        }
        let next = x + error / slope;
        x = if step < 12 && next > lo && next < hi {
            next
        } else {
            (lo + hi) * 0.5
        };
    }
    x
}

// p[a] = max(0, shifted[a] - cut). Removing a nonpositive entry
// can only increase the cut, so discarded entries never re-enter.
fn threshold(plays: &[f32], n: usize, i: usize, action: usize, delta: f64) -> (f64, usize) {
    let mut cut = f64::NEG_INFINITY;
    let mut count = usize::MAX;
    loop {
        let mut sum = -1.;
        let mut active = 0;
        for (a, column) in plays.chunks_exact(n).enumerate() {
            let p = f64::from(column[i]) + if a == action { delta } else { 0. };
            if p > cut {
                sum += p;
                active += 1;
            }
        }
        if active == count {
            return (cut, active);
        }
        count = active;
        // A nearly pure hand can round the new cut down,
        // re-admitting a dropped action forever.
        // Keep the cut monotone: each pass drops an action or stops.
        cut = cut.max(sum / active as f64);
    }
}

#[test]
fn project_nearly_pure_three_way_hand() {
    // A measured river strategy once alternated between 2 and 3 active moves.
    let mut hand = [9.1493766e-17, 6.5335794e-17, 1.];
    project(&[1.], 2, 0.35, &mut hand).unwrap();
    assert_eq!(hand, [0.325, 0.325, 0.35]);
}
