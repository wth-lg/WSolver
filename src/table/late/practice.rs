//! Pick clear model comparisons for drills. The thresholds here are study
//! heuristics. They do not provide confidence intervals after selection,
//! bounds on training error, or claims about other betting trees.

mod round;
pub use round::{Answer, Drill, Prompt};

use super::chart::{Chart, Prices};
use crate::table::Action;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exercise {
    pub node: usize,
    pub actor: usize,
    pub class: usize,
    /// Column shared by both charts.
    pub column: usize,
    pub action: Action,
    /// Smaller frequency of this action in the two frozen strategies.
    pub frequency: f64,
    /// Smallest remaining separation over both fits and all alternatives,
    /// in quarter-blind ticks. See [Prices::practice].
    pub margin: f64,
}

impl Prices {
    /// Keep clear decisions on two separately trained and priced profiles.
    /// Use one stream in chronological order. The second training starts
    /// at or after the end of the first chart's pricing interval.
    ///
    /// Require a common 80% action and at least 0.1% of the range, 64
    /// reached training deals and 100 effective pricing deals on both
    /// runs. Do not use an untrained actor or earlier action. For later
    /// unknown play, allow the worst sampled continuation for the chosen
    /// action and the best for its rival. Retain a gap above 0.05 bb
    /// after also subtracting three paired test SEs of the original,
    /// fixed-policy difference. The two adjustments address different
    /// sources of uncertainty. The SE is not an SE for the endpoints.
    pub fn practice(&self, confirmation: &Self) -> Result<Vec<Exercise>, &'static str> {
        if self.seed != confirmation.seed
            || self.proposals.end > confirmation.training.start
            || [self, confirmation].iter().any(|p| {
                p.training.is_empty()
                    || p.proposals.is_empty()
                    || p.training.end > p.proposals.start
            })
        {
            return Err("Use ordered, separate training and pricing intervals on one deal stream.");
        }
        let mut out = Vec::new();
        for c in &self.charts {
            let other = confirmation
                .chart(c.node)
                .filter(|d| d.actor == c.actor && d.actions == c.actions)
                .ok_or("Use the same decisions in both charts.")?;
            for class in 0..c.classes.len() {
                if let (Some(mut x), Some(y)) = (candidate(c, class), candidate(other, class))
                    && x.column == y.column
                {
                    x.frequency = x.frequency.min(y.frequency);
                    x.margin = x.margin.min(y.margin);
                    out.push(x);
                }
            }
        }
        Ok(out)
    }
}

fn candidate(c: &Chart, class: usize) -> Option<Exercise> {
    const MIN_GAP_BB: f64 = 0.05;
    const TICKS_PER_BB: f64 = 4.;
    let row = c.classes.get(class)?;
    let q = row.conditional.as_ref()?;
    let mix = q.mix.as_ref()?;
    if c.actions.len() < 2
        || mix.len() != c.actions.len()
        || q.values.len() != c.actions.len()
        || !q.effective_samples.is_finite()
        || !q.share.is_finite()
        || row.training.reached < 64
        || q.actor_fallback != 0
        || q.prefix_fallback != 0
        || q.effective_samples < 100.
        || q.share < 0.001
    {
        return None;
    }
    let column = mix.iter().position(|p| (0.8..=1.0).contains(p))?;
    let low = c.continuation(class, column)?.low;
    let mut margin = f64::INFINITY;
    for j in 0..c.actions.len() {
        if j != column {
            let high = c.continuation(class, j)?.high;
            let se = q.difference(column, j)?.standard_error?;
            let gap = low - high - 3. * se;
            if !gap.is_finite() || gap <= MIN_GAP_BB * TICKS_PER_BB {
                return None;
            }
            margin = margin.min(gap);
        }
    }
    Some(Exercise {
        node: c.node,
        actor: c.actor,
        class,
        column,
        action: *c.actions.get(column)?,
        frequency: mix[column],
        margin,
    })
}
