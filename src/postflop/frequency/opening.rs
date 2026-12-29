use super::super::Layout;

/// A fixed rate for a single action across all deals at the opening decision.
/// The distribution is fixed because neither player has yet acted. Shares at
/// later decisions generally depend on both strategies.
pub struct Opening {
    column: usize,
    actions: usize,
    target: f64,
    weights: Box<[f64]>,
    opponent: Box<[f64]>,
    order: Box<[(f64, usize)]>,
}

impl Opening {
    /// Use the action's exact [key](crate::navigation::Choice::key) and a
    /// fraction in [0, 1]. Current frequency targets start from a free game.
    pub fn new(layout: &Layout, key: &str, target: f64) -> Result<Self, String> {
        if !layout.tree().spot().locks.is_empty() {
            return Err("start from a study without hand locks".into());
        }
        if !(0.0..=1.0).contains(&target) {
            return Err("expected a frequency between zero and one".into());
        }
        let root = layout
            .tree()
            .decisions()
            .first()
            .ok_or("no opening decision")?;
        if root.player != 0 || root.choices.len() < 2 {
            return Err("choose an opening with at least two moves".into());
        }
        let column = root.choice(key)?.column;
        let [us, them] = layout.ranges();
        let [a, b] = [us, them].map(|r| r.iter().map(|h| h.weight).fold(0., f32::max));
        let mut weights = vec![0.; us.len()];
        let mut opponent = vec![0.; us.len()];
        for (i, hand) in us.iter().enumerate() {
            // Same unit-maximum f32 reaches as Compact. Sum compatible
            // weights directly to preserve tiny rows behind heavy blockers.
            let mass = them
                .iter()
                .filter(|h| !hand.overlaps(h))
                .map(|h| f64::from(h.weight / b))
                .sum::<f64>();
            opponent[i] = mass;
            weights[i] = f64::from(hand.weight / a) * mass;
        }
        if weights.iter().all(|&w| w == 0.) {
            return Err("no compatible deals at the opening".into());
        }
        Ok(Self {
            column,
            actions: root.choices.len(),
            target,
            weights: weights.into_boxed_slice(),
            opponent: opponent.into_boxed_slice(),
            order: vec![(0., 0); us.len()].into_boxed_slice(),
        })
    }

    /// Object and its owned arrays. Sorting uses the same storage on each call.
    pub fn bytes(layout: &Layout) -> usize {
        size_of::<Self>()
            + layout.ranges()[0].len() * (2 * size_of::<f64>() + size_of::<(f64, usize)>())
    }

    pub fn column(&self) -> usize {
        self.column
    }
    pub fn target(&self) -> f64 {
        self.target
    }

    /// Relative mass for each opening hand, in layout order. Includes card
    /// removal. Impossible hands contribute zero. Divide by the sum for shares.
    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    /// Total compatible opponent reach per hand when the heaviest opponent
    /// hand has weight one. A conditional EV times this is a counterfactual value.
    pub fn opponent_mass(&self) -> &[f64] {
        &self.opponent
    }

    /// Apply [the projection](super::project) for this opening.
    pub fn project(&self, policy: &mut [f32]) -> Result<(), &'static str> {
        if policy.len() != self.actions * self.weights.len() {
            return Err("wrong number of opening strategy cells");
        }
        super::project(&self.weights, self.column, self.target, policy)
    }

    /// Optimize the opening choice against fixed opponent play. Supply
    /// action-major counterfactual values with optimal play thereafter.
    /// Write the counterfactual response value for each hand into `out`.
    /// The return value is the average response EV over all compatible deals.
    ///
    /// A unit of the target consumes the same deal mass however it is spent.
    /// Assign it in descending order of conditional gain over the best other
    /// action. An exchange from lower to higher gain can only improve value.
    /// All equally profitable hands at the boundary use the same fraction.
    pub fn best_response(&mut self, values: &[f32], out: &mut [f32]) -> Result<f64, &'static str> {
        let n = self.weights.len();
        if values.len() != n * self.actions
            || out.len() != n
            || !values.iter().all(|v| v.is_finite())
        {
            return Err("expected finite opening action values and one result per hand");
        }
        let chosen = &values[self.column * n..][..n];
        out.fill(f32::NEG_INFINITY);
        for (a, col) in values.chunks_exact(n).enumerate() {
            if a != self.column {
                for (cell, &v) in out.iter_mut().zip(col) {
                    *cell = cell.max(v);
                }
            }
        }
        let mut live = 0;
        for i in 0..n {
            if self.weights[i] > 0. {
                let gain = (f64::from(chosen[i]) - f64::from(out[i])) / self.opponent[i];
                self.order[live] = (gain, i);
                live += 1;
            } else {
                out[i] = 0.;
            }
        }
        let total = self.weights.iter().sum::<f64>();
        let mut left = total * self.target;
        let order = &mut self.order[..live];
        order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let mut start = 0;
        let mut ev = 0.;
        while start < live {
            let mut end = start + 1;
            while end < live && order[start].0 == order[end].0 {
                end += 1;
            }
            let group = &order[start..end];
            let mass = group.iter().map(|&(_, i)| self.weights[i]).sum::<f64>();
            let p = if self.target == 1. {
                1.
            } else {
                (left / mass).clamp(0., 1.)
            };
            for &(_, i) in group {
                let value = (1. - p) * f64::from(out[i]) + p * f64::from(chosen[i]);
                out[i] = value as f32;
                ev += self.weights[i] * (value / self.opponent[i]);
            }
            left -= mass;
            start = end;
        }
        Ok(ev / total)
    }
}
