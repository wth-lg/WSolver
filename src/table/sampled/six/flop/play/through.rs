//! Keep this practice deal private across independently trained streets.
use super::{Action, Arc, AtomicBool, Ordering, Practice, Study};
use crate::table::streets::Street;

#[derive(Clone)]
pub(super) struct Round {
    study: Arc<Study>,
    line: Vec<(usize, Action)>,
}

impl Practice {
    /// Choose before the first move. By default practice plays a single street.
    pub fn play_to_river(&mut self, yes: bool) -> Result<(), &'static str> {
        if self.history.len() != self.entered_after || !self.previous.is_empty() {
            return Err("Choose how far to play before the first action.");
        }
        self.through = yes;
        Ok(())
    }

    pub fn playing_through(&self) -> bool {
        self.through
    }

    /// The public record of completed rounds, excluding the current round.
    pub fn past(&self) -> impl Iterator<Item = (Street, &[(usize, Action)])> {
        self.previous
            .iter()
            .map(|r| (r.study.plan().start().street(), r.line.as_slice()))
    }

    /// Return each street's original policy for review after the hand.
    /// Evaluate moves separately under the assumptions of that street.
    /// Skip the first [Self::entered_after] actions of the first round
    /// when grading, since they were part of the initial situation.
    /// Empty during play and while waiting for another card.
    pub fn review(&self) -> impl Iterator<Item = (&Arc<Study>, &[(usize, Action)])> {
        let count = if self.payments().is_some() {
            self.previous.len() + 1
        } else {
            0
        };
        self.previous
            .iter()
            .map(|r| (&r.study, r.line.as_slice()))
            .chain(std::iter::once((&self.study, self.history())))
            .take(count)
    }

    /// Pause on a completed round while the learner still faces later play.
    /// If they fold, remaining players finish this round and check down.
    pub fn waiting(&self) -> bool {
        let n = self.node();
        self.through
            && n.actor().is_none()
            && n.street() != Street::River
            && n.live_mask().count_ones() > 1
            && n.live_mask() & (1 << self.hero()) != 0
            && n.committed()[self.hero()] < self.study.plan().start().game().stacks[self.hero()]
    }

    /// At the break the learner can opt out of later betting.
    pub fn check_down(&mut self) -> Result<(), &'static str> {
        if !self.waiting() {
            return Err("Finish the current betting round first.");
        }
        self.through = false;
        Ok(())
    }

    /// Deal just the next community card. No private cards enter training.
    /// The caller can keep this hand intact on cancellation or a failed fit.
    pub fn next_street(&self, percent: u32, stop: &AtomicBool) -> Result<Option<Self>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !self.waiting() {
            return Err("There is no betting round to deal yet.".into());
        }
        let card = self.deal.board[self.board().len()];
        let f = self.study.advance(&self.history, card)?;
        let plan = Arc::new(f.plan(&[f.bet_percent(percent)?], &[])?);
        let prior = self.study.options();
        let mut o = plan.options();
        o.threads = prior.threads;
        o.max_memory_mb = prior.max_memory_mb;
        o.seed = prior.seed;
        // Reserve room between training blocks for the built-in price
        // samples. Both rounds finish before the private practice stream.
        let attempts = u64::from(prior.batches) * prior.batch_size as u64;
        o.start = prior.start + 20_000_000.max(attempts + 4_000_000);
        let Some(study) = plan.train(o, self.study.rule(), self.study.sampling(), stop)? else {
            return Ok(None);
        };
        let mut next = self.clone();
        next.previous.push(Round {
            study: next.study,
            line: std::mem::take(&mut next.history),
        });
        next.study = Arc::new(study);
        next.index = next.study.plan().tree().root().index();
        Ok(Some(next))
    }
}
