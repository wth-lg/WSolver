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
                if let (Ok(mut x), Ok(y)) = (c.practice_check(class), other.practice_check(class))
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

/// First reason a single chart cannot support a practice answer.
/// More than one check can fail for the same class.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skip {
    /// Invalid row, missing price inputs or unavailable paired error.
    Unavailable,
    /// The class did not reach this decision in pricing.
    OffPath,
    /// The player or an earlier move used play without training support.
    Untrained,
    /// Below 0.1% of the hands at this decision.
    Rare,
    /// Fewer than 64 training deals reached the decision with this class.
    FewTraining,
    /// Fewer than 100 effective pricing deals.
    FewPricing,
    /// No single action has at least 80% of the play.
    Mixed,
    /// The most frequent action fell short against at least one alternative.
    /// Indices follow chart order. The weakest adjusted margin can be negative.
    InsufficientEdge {
        column: usize,
        rival: usize,
        margin: f64,
    },
}

/// Cost of allowing for missing play and sampling variation on one run.
/// All four fields are measured in quarter-blind ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    /// Estimated net of the first move minus that of the second.
    pub lead: f64,
    /// One paired standard error with both policies frozen.
    pub standard_error: f64,
    /// Worst drop in this comparison from unseen later play on these deals.
    pub continuation_cost: f64,
    /// Lead after the continuation cost and three paired standard errors.
    pub adjusted: f64,
}

impl Chart {
    /// Inspect any two distinct action columns at this decision.
    /// Earlier moves keep their original reach weights. The paired error
    /// describes the original difference, not the continuation endpoints.
    /// This comparison alone does not qualify a hand for practice.
    pub fn practice_edge(&self, class: usize, column: usize, rival: usize) -> Option<Edge> {
        if column == rival || column >= self.actions.len() || rival >= self.actions.len() {
            return None;
        }
        let info = self.classes.get(class)?.conditional.as_ref()?;
        let low = self.continuation(class, column)?.low;
        let high = self.continuation(class, rival)?.high;
        let standard_error = info.difference(column, rival)?.standard_error?;
        let first = info.values.get(column)?.ticks;
        let second = info.values.get(rival)?.ticks;
        let lead = first - second;
        let continuation_cost = (first - low) + (high - second);
        let adjusted = low - high - 3. * standard_error;
        if !lead.is_finite() || !continuation_cost.is_finite() || !adjusted.is_finite() {
            return None;
        }
        Some(Edge {
            lead,
            standard_error,
            continuation_cost,
            adjusted,
        })
    }
}

impl Chart {
    /// Apply the [Prices::practice] checks to one class in one run.
    /// An exercise needs the same qualifying move on a second run.
    /// All margins use quarter-blind ticks.
    pub fn practice_check(&self, class: usize) -> Result<Exercise, Skip> {
        let row = self.classes.get(class).ok_or(Skip::Unavailable)?;
        let q = row.conditional.as_ref().ok_or(Skip::OffPath)?;
        if q.actor_fallback != 0 || q.prefix_fallback != 0 {
            return Err(Skip::Untrained);
        }
        let mix = q.mix.as_ref().ok_or(Skip::Unavailable)?;
        if self.actions.len() < 2
            || mix.len() != self.actions.len()
            || q.values.len() != self.actions.len()
            || !q.effective_samples.is_finite()
            || !q.share.is_finite()
        {
            return Err(Skip::Unavailable);
        }
        if q.share < 0.001 {
            return Err(Skip::Rare);
        }
        if row.training.reached < 64 {
            return Err(Skip::FewTraining);
        }
        if q.effective_samples < 100. {
            return Err(Skip::FewPricing);
        }
        let column = mix
            .iter()
            .position(|p| (0.8..=1.0).contains(p))
            .ok_or(Skip::Mixed)?;
        let mut margin = f64::INFINITY;
        let mut rival = 0;
        for j in 0..self.actions.len() {
            if j == column {
                continue;
            }
            let gap = self
                .practice_edge(class, column, j)
                .ok_or(Skip::Unavailable)?
                .adjusted;
            if gap < margin {
                margin = gap;
                rival = j;
            }
        }
        const MIN_GAP_BB: f64 = 0.05;
        const TICKS_PER_BB: f64 = 4.;
        if margin <= MIN_GAP_BB * TICKS_PER_BB {
            return Err(Skip::InsufficientEdge {
                column,
                rival,
                margin,
            });
        }
        Ok(Exercise {
            node: self.node,
            actor: self.actor,
            class,
            column,
            action: self.actions[column],
            frequency: mix[column],
            margin,
        })
    }
}
