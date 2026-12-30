//! Practice a fixed six-seat decision using disjoint pricing samples.
//! The second sample repeats the price check with the same frozen policies.
//! It cannot measure uncertainty in those policies or certify an equilibrium.
use super::super::chart::{Estimate, Options, Row};
use super::{Chart, Profile};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Ahead of every other move on both samples by more than two paired SEs.
    Ahead,
    /// The same alternative clears the threshold on both samples.
    Behind,
    /// Sampling noise, a tie or a change in order prevents a clear result.
    Unresolved,
}

/// Prices in half-blind ticks. Positive differences favor the selected action.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    pub chosen: usize,
    pub other: usize,
    pub differences: [Estimate; 2],
    pub outcome: Outcome,
}

pub struct Drill {
    samples: [Chart; 2],
    eligible: Vec<usize>,
}

impl Profile {
    /// Keep the usual Study cards as the first sample. Start the second
    /// after the first and beyond the built-in local continuation presets.
    pub fn drill(&self, node: usize, cancel: &AtomicBool) -> Result<Option<Drill>, String> {
        let Some(first) = self.study_chart(node, cancel)? else {
            return Ok(None);
        };
        let range = &first.interval.proposals;
        let o = self.options();
        let options = Options {
            skip: range.end.max(90_000_000) - self.proposals().end,
            proposals: (range.end - range.start) as u32,
            threads: o.threads,
            max_memory_mb: o.max_memory_mb,
        };
        let Some(second) = self.chart_with(node, options, first.sampling, cancel)? else {
            return Ok(None);
        };
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = first.actions.len();
        let eligible = first
            .classes
            .iter()
            .zip(&second.classes)
            .enumerate()
            .filter_map(|(i, (a, b))| (supported(a, n) && supported(b, n)).then_some(i))
            .collect();
        Ok(Some(Drill {
            samples: [first, second],
            eligible,
        }))
    }
}

fn supported(row: &Row, n: usize) -> bool {
    let Some(v) = row.supported() else {
        return false;
    };
    row.training.counterfactual >= 100
        && v.effective_samples >= 100.
        && v.mix.is_some()
        && (0..n).all(|i| {
            (0..i).all(|j| {
                v.difference(i, j).is_some_and(|p| {
                    p.ticks.is_finite()
                        && p.standard_error.is_some_and(|s| s.is_finite() && s >= 0.)
                })
            })
        })
}

impl Drill {
    pub fn samples(&self) -> &[Chart; 2] {
        &self.samples
    }

    /// Class indices in grid order, with all suit combinations seen in
    /// training and no fallback in either sample. The count and error
    /// thresholds are teaching heuristics. They do not test for an equilibrium.
    pub fn eligible(&self) -> &[usize] {
        &self.eligible
    }

    /// Draw from the first sample's conditional class mass. Exclude any
    /// classes already presented this round, so each hand appears at most once.
    pub fn draw(&self, unit: f64, seen: &[usize]) -> Option<usize> {
        if !(0.0..1.0).contains(&unit) {
            return None;
        }
        let choices = || self.eligible.iter().copied().filter(|i| !seen.contains(i));
        let weight = |i: usize| self.samples[0].classes[i].weight;
        let mut remaining = unit * choices().map(weight).sum::<f64>();
        let mut last = None;
        for i in choices() {
            remaining -= weight(i);
            if remaining < 0. {
                return Some(i);
            }
            last = Some(i);
        }
        last
    }

    /// Compare with the toughest alternative, prioritizing a consistent
    /// loss, then unclear pairs, then clear wins. Break ties by average gap.
    pub fn grade(&self, hand: usize, chosen: usize) -> Option<Grade> {
        self.eligible.binary_search(&hand).ok()?;
        let n = self.samples[0].actions.len();
        if chosen >= n {
            return None;
        }
        let mut result = None;
        let mut key = (3, f64::INFINITY);
        for other in (0..n).filter(|&j| j != chosen) {
            let gap = |c: &Chart| {
                c.classes[hand]
                    .conditional
                    .as_ref()?
                    .difference(chosen, other)
            };
            let differences = [gap(&self.samples[0])?, gap(&self.samples[1])?];
            let [a, b] = differences;
            let (t, u) = (2. * a.standard_error?, 2. * b.standard_error?);
            let (rank, outcome) = if a.ticks < -t && b.ticks < -u {
                (0, Outcome::Behind)
            } else if a.ticks > t && b.ticks > u {
                (2, Outcome::Ahead)
            } else {
                (1, Outcome::Unresolved)
            };
            let candidate = (rank, differences[0].ticks + differences[1].ticks);
            if candidate < key {
                key = candidate;
                result = Some(Grade {
                    chosen,
                    other,
                    differences,
                    outcome,
                });
            }
        }
        result
    }
}
