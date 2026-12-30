//! A bounded comparison for the local six-seat lesson.
use super::super::chart::Options;
use super::{Challenge, Chart, Continuation, Profile, Sampling, TrainingDraws};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Original and locally trained strategies priced on the same cards.
/// The strategies may produce different responses to the chosen action.
/// Every price here starts at the first decision of the continuation.
pub struct Comparison {
    pub continuation: Continuation,
    pub original: Chart,
    pub retrained: Chart,
}

impl Comparison {
    /// Fit and score after both price checks. Use the same proposal offsets
    /// across the preset's methods. Call [Continuation::challenge] directly
    /// to reserve other intervals or choose different limits.
    pub fn test(&self, stop: &AtomicBool) -> Result<Option<Challenge>, String> {
        let c = &self.continuation;
        let start = 50_000_000u64
            .max(self.original.interval.proposals.end)
            .max(self.retrained.interval.proposals.end);
        c.challenge(
            start.saturating_sub(c.proposals().end),
            c.test_options(),
            stop,
        )
    }
}

impl Profile {
    /// Budget for fitting and testing one alternative at each seat. The
    /// second opening total nearly doubles the work per deal. Use half
    /// as many deals for that menu and halve again for larger trees
    /// with reraises. The six update rules use identical intervals.
    pub fn response_options(&self) -> super::super::evaluate::Options {
        let two = self.decisions().iter().any(|d| {
            d.actions
                .iter()
                .filter(|a| matches!(a, super::Action::RaiseTo(_)))
                .count()
                > 1
        });
        let fit = self.fit_count(if two { 262_144 } else { 524_288 });
        super::super::evaluate::Options {
            fit,
            test: fit / 4,
            threads: self.options().threads,
            max_memory_mb: self.options().max_memory_mb,
        }
    }

    /// Price this decision after the proposals reserved by [Self::response_options].
    /// A player acting again can have little support for some hands.
    /// Mix uniform cards into that seat's proposal. A line of folds
    /// keeps the full deck sampler, with folded cards still removed.
    pub fn study_chart(&self, node: usize, cancel: &AtomicBool) -> Result<Option<Chart>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let seat = self
            .decision(node)
            .ok_or("Choose a six-seat decision.")?
            .actor;
        let line = self.earlier(node);
        let sampling = if line
            .iter()
            .all(|(d, i)| d.actions[*i] == super::Action::Fold)
        {
            Sampling::Uniform
        } else if line.iter().any(|(d, _)| d.actor == seat) {
            Sampling::Balanced
        } else {
            Sampling::Focused
        };
        let proposals = match line.len() {
            0 => 65_536,
            1 => 98_304,
            2 => 163_840,
            _ => 262_144,
        };
        let check = self.response_options();
        let prices = Options {
            skip: u64::from(check.fit + check.test),
            proposals,
            threads: check.threads,
            max_memory_mb: check.max_memory_mb,
        };
        self.chart_with(node, prices, sampling, cancel)
    }

    /// Repeat the selected decision with extra training for everyone
    /// from there on. Preserve prior moves. Earlier choices have larger
    /// subtrees, so use fewer attempts to stay within the work limits.
    ///
    /// Uses the opening seed, rule, worker count and per-phase storage
    /// limit. Reserve proposals before 2,200,000 for the opening lesson,
    /// with at least a million after any longer original training run.
    /// Reserve the next 400,000 after training for separate checks.
    pub fn compare_from(
        self: &Arc<Self>,
        node: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Comparison>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if node == 0 || self.decision(node).is_none() {
            return Err("Choose a decision after the first player acts.".into());
        }
        let (goal, proposals) = match self.earlier(node).len() {
            1 => (12_288, 98_304),
            2 => (20_480, 163_840),
            3 | 4 => (32_768, 262_144),
            _ => (32_768, 1_048_576),
        };
        let batches = 60;
        let batch_size =
            super::train::comparison_batch(self.tree().node(node).unwrap(), batches, goal);
        let training = super::Options {
            start: (self.proposals().end + 1_000_000).max(2_200_000),
            batches,
            batch_size,
            ..self.options()
        };
        let Some(continuation) = self.train_from(node, training, TrainingDraws::Mixed, cancel)?
        else {
            return Ok(None);
        };
        let prices = Options {
            proposals,
            skip: 400_000,
            threads: training.threads,
            max_memory_mb: training.max_memory_mb,
        };
        // Identical prefix, proposal, seed and absolute start. Apply the
        // same correction to blockers, including every prior fold.
        let Some(retrained) = continuation.chart_with(node, prices, Sampling::Balanced, cancel)?
        else {
            return Ok(None);
        };
        let before = Options {
            skip: retrained.interval.proposals.start - self.proposals().end,
            ..prices
        };
        let Some(original) = self.chart_with(node, before, Sampling::Balanced, cancel)? else {
            return Ok(None);
        };
        debug_assert_eq!(original.interval, retrained.interval);
        debug_assert_eq!(original.line_probability, retrained.line_probability);
        Ok(Some(Comparison {
            continuation,
            original,
            retrained,
        }))
    }
}
