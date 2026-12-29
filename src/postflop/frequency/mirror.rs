//! One coupled decision followed by ordinary per-hand decisions.
use super::{Opening, project_scores};
use crate::postflop::Layout;

/// Optimistic mirror descent with a Euclidean distance weighted by legal
/// deal mass. Each round, play [Self::policy], then call [Self::observe]
/// with the counterfactual action values against the opponent's strategy.
/// Later decisions may still use their usual CFR updates.
///
/// For centered conditional action values g, update an anchor z and
/// predict the next policy x using the same observation:
///
/// - z' = project(z + step × g)
/// - x' = project(z' + step × g)
///
/// Projection enforces one opening frequency. The step starts at most at
/// 1/pot. Accumulate V, the sum over rounds of the deal-weighted mean of
/// ||g - previous_g||², starting with previous_g = 0. Limit the step to
/// 2/√V and keep absolute increments within 256 even for rare hands.
///
/// Inspired by [adaptive optimistic mirror descent](https://proceedings.mlr.press/v134/hsieh21a.html)
/// and [predictive CFR](https://proceedings.mlr.press/v97/farina19a.html).
/// This schedule is experimental. Evaluate the averaged profile with
/// constrained best responses to measure the actual gap.
pub struct Mirror {
    rule: Opening,
    anchor: Box<[f32]>,
    play: Box<[f32]>,
    previous: Box<[f64]>,
    variation: f64,
    floor: f64,
}

impl Mirror {
    /// Begin at the projection of uniform play. `target` is a fraction.
    pub fn new(layout: &Layout, key: &str, target: f64) -> Result<Self, String> {
        let rule = Opening::new(layout, key, target)?;
        let actions = layout.tree().decisions()[0].choices.len();
        let cells = actions * rule.weights().len();
        let mut play = vec![1. / actions as f32; cells].into_boxed_slice();
        rule.project(&mut play)?;
        Ok(Self {
            rule,
            anchor: play.clone(),
            play,
            previous: vec![0.; cells].into_boxed_slice(),
            variation: 0.,
            floor: f64::from(layout.tree().spot().pot),
        })
    }

    /// Struct and owned memory, including the opening rule.
    pub fn bytes(layout: &Layout) -> usize {
        let actions = layout
            .tree()
            .decisions()
            .first()
            .map_or(0, |d| d.choices.len());
        let cells = actions * layout.ranges()[0].len();
        size_of::<Self>() - size_of::<Opening>()
            + Opening::bytes(layout)
            + cells * (2 * size_of::<f32>() + size_of::<f64>())
    }

    pub fn opening(&self) -> &Opening {
        &self.rule
    }

    /// Feasible play, one column per action in the layout's hand order.
    pub fn policy(&self) -> &[f32] {
        &self.play
    }

    /// As in [Opening::best_response], supply values with optimal continuation.
    pub fn best_response(&mut self, values: &[f32], out: &mut [f32]) -> Result<f64, &'static str> {
        self.rule.best_response(values, out)
    }

    /// Supply one counterfactual value per policy cell, including compatible
    /// opponent reach. Impossible rows have no effect. Finite values are
    /// required even on unused rows. Reuses the buffers allocated at creation.
    pub fn observe(&mut self, values: &[f32]) -> Result<(), &'static str> {
        if values.len() != self.play.len() || !values.iter().all(|v| v.is_finite()) {
            return Err("expected a finite value for every opening score");
        }
        let weights = self.rule.weights();
        let n = weights.len();
        let actions = values.len() / n;
        let mut change = 0.;
        let mut peak = 0.0_f64;
        for (i, &mass) in weights.iter().enumerate() {
            if mass == 0. {
                continue;
            }
            // Per-hand constants cancel on the simplex. Remove the mean
            // before computing variation so a common shift costs nothing.
            let mean = values[i..]
                .iter()
                .step_by(n)
                .map(|&x| f64::from(x))
                .sum::<f64>()
                / actions as f64;
            for j in (i..values.len()).step_by(n) {
                let g = (f64::from(values[j]) - mean) / self.rule.opponent_mass()[i];
                peak = peak.max(g.abs());
                change += mass * (g - self.previous[j]).powi(2);
                self.previous[j] = g;
            }
        }
        self.variation += change / weights.iter().sum::<f64>();
        self.floor = self.floor.max(peak / 256.);
        let step = self.floor.max(0.5 * self.variation.sqrt()).recip();
        let project =
            |row: &mut [f32]| project_scores(weights, self.rule.column(), self.rule.target(), row);
        for (z, &g) in self.anchor.iter_mut().zip(&self.previous) {
            *z = (f64::from(*z) + step * g) as f32;
        }
        project(&mut self.anchor)?;
        for ((x, &z), &g) in self.play.iter_mut().zip(&self.anchor).zip(&self.previous) {
            *x = (f64::from(z) + step * g) as f32;
        }
        project(&mut self.play)
    }
}
