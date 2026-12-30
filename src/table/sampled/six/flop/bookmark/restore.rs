use super::{Bookmark, Options, Round, SEATS, Study};
use crate::table::sampled::six::Opening;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

impl Round {
    fn options(&self, defaults: Options, threads: usize) -> Result<Options, String> {
        self.bounded(defaults)?;
        let opts = Options {
            seed: self.seed,
            start: self.start,
            batches: self.batches,
            batch_size: self.batch_size,
            threads,
            max_memory_mb: 256,
        };
        opts.validate()?;
        Ok(opts)
    }

    fn check_line(&self) -> Result<(), &'static str> {
        if self.actions.len() > 3 * SEATS
            || self.actions.iter().any(|(seat, _)| *seat >= SEATS)
            || self.bets.is_empty()
            || self.bets.len() > 2
            || self.raises.len() > 2
        {
            return Err("This saved betting round does not fit a six-seat lesson.");
        }
        Ok(())
    }
}

impl Bookmark {
    pub(super) fn check_shape(&self) -> Result<(), &'static str> {
        let cards = &self.board;
        if !(3..=5).contains(&cards.len())
            || self.streets.len() != cards.len() - 2
            || cards
                .iter()
                .enumerate()
                .any(|(i, c)| *c >= 52 || cards[..i].contains(c))
        {
            return Err("Choose three to five distinct board cards and one record per street.");
        }
        self.preflop.check_line()?;
        for street in &self.streets {
            street.round.check_line()?;
        }
        Ok(())
    }
    /// Refit the policy on the current street. Reconstruct earlier ranges one
    /// street at a time, releasing each complete strategy before training the
    /// next. Returns None when cancelled. Bound the file size before decoding.
    pub fn restore(&self, threads: usize, stop: &AtomicBool) -> Result<Option<Study>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.check_shape()?;
        let cards = &self.board;
        let (game, defaults) = self.preflop.opening()?;
        let opts = self.preflop.options(defaults, threads)?;
        let mut start = {
            let opening = Opening::new(&game)?;
            if opening
                .tree()
                .replay(&self.preflop.actions)?
                .actor()
                .is_some()
            {
                return Err("The saved preflop round is unfinished.".into());
            }
            let Some(profile) = opening.train_rule(opts, self.preflop.rule, stop)? else {
                return Ok(None);
            };
            profile.flop(&self.preflop.actions, [cards[0], cards[1], cards[2]])?
        };
        for (i, street) in self.streets.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let round = &street.round;
            let plan = Arc::new(start.plan(&round.bets, &round.raises)?);
            let next = cards.get(i + 3);
            let open = plan.tree().replay(&round.actions)?.actor().is_some();
            if open != next.is_none() {
                return Err(
                    "Finish earlier rounds and leave a decision open on the last street.".into(),
                );
            }
            let opts = round.options(
                Options {
                    batches: 80,
                    ..plan.options()
                },
                threads,
            )?;
            let Some(study) = plan.train(opts, round.rule, street.sampling, stop)? else {
                return Ok(None);
            };
            let Some(&card) = next else {
                return Ok(Some(study));
            };
            start = study.advance(&round.actions, card)?;
        }
        Err("Choose a postflop decision.".into())
    }
}
