//! Compare two full solves at exactly one public decision. Both fresh
//! solves use the same tree, limits, private ranges and action constraints.
mod switch;
use super::{Analysis, Card, Evaluator, Layout, Measurement, Options, Stop, check, study::Study};
use crate::postflop::update::METHODS;
use std::sync::atomic::AtomicBool;
pub use switch::{Changes, Effect, HandChange, Shared};

#[derive(Debug)]
pub struct Trial {
    /// Stable method key.
    pub method: &'static str,
    pub name: &'static str,
    pub kept: Measurement,
    pub last: Measurement,
    pub checks: u32,
    pub stop: Stop,
    pub evaluator: Evaluator,
    pub workers: usize,
    /// Prices and play of the retained average. Values are in ticks.
    pub analysis: Analysis,
}

/// Only constructed from one study. The first trial uses its original method.
#[derive(Debug)]
pub struct Comparison {
    node: usize,
    board: Box<[Card]>,
    peak: usize,
    trials: [Trial; 2],
}

impl Comparison {
    pub fn node(&self) -> usize {
        self.node
    }
    pub fn board(&self) -> &[Card] {
        &self.board
    }
    pub fn trials(&self) -> &[Trial; 2] {
        &self.trials
    }
    /// One solver plus both decision reports. Excludes the caller,
    /// input, runtime overhead and allocator bookkeeping.
    pub fn peak_bytes(&self) -> usize {
        self.peak
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    /// Zero for the original method and one for the alternative.
    pub index: usize,
    /// None at the start of each solve.
    pub measurement: Option<Measurement>,
}

impl Study {
    /// Resolve the same decision with two update rules. The time limit
    /// applies to each training run. A measured gain is specific to that
    /// three-player profile, with all locks in effect.
    pub fn compare_at(
        &self,
        node: usize,
        board: &[Card],
        alternative: &str,
        cancel: &AtomicBool,
        mut report: impl FnMut(Progress) + Send,
    ) -> Result<Comparison, String> {
        check(cancel)?;
        let other = METHODS
            .iter()
            .find(|m| m.2 == alternative)
            .ok_or("choose a known second method")?;
        if self.method == alternative {
            return Err("choose a different second method".into());
        }
        let plan = self.prepare_auto(cancel)?;
        plan.layout
            .columns(node, board)
            .ok_or("choose a decision and its exact visible board")?;
        let mut base = plan.options;
        let mut first = plan.selection;
        // Each measured solve already includes the policy, traversal
        // scratch and workers used by pricing. Retain two reports as well.
        // Near a budget boundary, reserving the reports can cost a worker.
        let reserve = plan.layout.cards().price_bytes();
        let (second, peak) = loop {
            check(cancel)?;
            let second = Options {
                method: other.0,
                ..base
            };
            let next = plan.layout.select(second)?;
            let peak = first.estimate.peak_bytes().max(next.estimate.peak_bytes()) + 2 * reserve;
            if peak <= self.memory_mib << 20 {
                first.estimate.check(self.memory_mib)?;
                next.estimate.check(self.memory_mib)?;
                break (second, peak);
            }
            if base.workers == 1 {
                return Err(format!(
                    "the two methods and their decision reports need {} MiB. Increase solver memory or choose a smaller study.",
                    peak.div_ceil(1 << 20)
                ));
            }
            base.workers -= 1;
            first = plan.layout.select(base)?;
        };

        let mut run = |layout: Layout, options: Options, index: usize| -> Result<Trial, String> {
            check(cancel)?;
            report(Progress {
                index,
                measurement: None,
            });
            let sol = layout.solve_auto(options, cancel, |m| {
                report(Progress {
                    index,
                    measurement: Some(m),
                })
            })?;
            check(cancel)?;
            let profile = sol.profile;
            let price = profile.analysis_cost(sol.workers, self.memory_mib)?;
            if price.bytes + reserve > peak {
                return Err("decision prices exceed the comparison estimate".into());
            }
            let analysis =
                profile.analyze_with_workers(node, board, sol.workers, self.memory_mib, cancel)?;
            let &(_, name, method) = METHODS.iter().find(|m| m.0 == options.method).unwrap();
            Ok(Trial {
                method,
                name,
                kept: sol.kept,
                last: sol.last,
                checks: sol.checks,
                stop: sol.stop,
                evaluator: profile.game().evaluator(),
                workers: sol.workers,
                analysis,
            })
        };
        let original = run(plan.layout, base, 0)?;
        // Release the first game, strategy and worker pool before the
        // second layout exists. Only the selected decision survives.
        let next = run(self.prepare_auto(cancel)?.layout, second, 1)?;
        check(cancel)?;
        let (a, b) = (&original.analysis, &next.analysis);
        let row = |h: &super::Hand| (h.index, h.cards, h.lock);
        if a.actions != b.actions
            || a.decision.seat != b.decision.seat
            || a.decision
                .hands
                .iter()
                .map(row)
                .ne(b.decision.hands.iter().map(row))
        {
            return Err("the hands or actions at this decision differ between evaluators".into());
        }
        Ok(Comparison {
            node,
            board: board.into(),
            peak,
            trials: [original, next],
        })
    }
}
