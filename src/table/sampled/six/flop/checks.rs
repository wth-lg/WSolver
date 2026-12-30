//! Shared budgets for the example and the desktop. All offsets count
//! proposals, including collisions. The two price checks deliberately
//! share a policy and use disjoint proposal intervals.
use super::{Flop, Prices, Study, Test};
use crate::table::sampled::chart::Options;
use std::sync::atomic::AtomicBool;

impl Flop {
    /// Round a fraction of the pot to the nearest tick, breaking ties up.
    /// Cap at the effective stack and use at least a big blind unless all-in.
    pub fn bet_percent(&self, percent: u32) -> Result<u32, &'static str> {
        if !(1..=1000).contains(&percent) {
            return Err("Use a bet from 1 to 1000 percent of the pot.");
        }
        let chips = (self.pot() * u64::from(percent) + 50) / 100;
        let cap = self.remaining()[self.first()];
        Ok(chips
            .max(u64::from(self.game.big_blind))
            .min(u64::from(cap)) as u32)
    }
}

/// Skip is relative to the previous phase. Fit and prices start after
/// training. Scoring starts after fitting. The ranges and the two hand
/// checks each use different proposal numbers.
pub struct Budgets {
    pub fit: Options,
    pub test: Options,
    pub range: Options,
    pub hand: [Options; 2],
}

impl Study {
    pub fn budgets(&self) -> Budgets {
        let n = self.plan().tree().node_count();
        let attempts = if n > 400 { 524_288 } else { 1_048_576 };
        let options = |proposals, skip| Options {
            proposals,
            skip,
            threads: self.options().threads,
            max_memory_mb: 128,
        };
        let fit = options(attempts, 0);
        let test = options(attempts / 4, 0);
        let range = options(262_144, u64::from(fit.proposals + test.proposals));
        let first = range.skip + u64::from(range.proposals);
        let hand = [options(65_536, first), options(65_536, first + 65_536)];
        Budgets {
            fit,
            test,
            range,
            hand,
        }
    }

    /// Compare a fitted change at each active seat. A player who folded
    /// preflop has the same fixed payment in both policies.
    pub fn test_replies(&self, cancel: &AtomicBool) -> Result<Option<Test>, String> {
        let b = self.budgets();
        let Some(r) = self.fit_replies(b.fit, cancel)? else {
            return Ok(None);
        };
        r.score(b.test, cancel)
    }

    /// Keep a second pass over the reached line separate from the
    /// original range and both hand checks, even after rejections.
    pub fn line_budgets(&self) -> (Options, [Options; 2]) {
        let Budgets {
            mut range,
            mut hand,
            ..
        } = self.budgets();
        let span = u64::from(range.proposals)
            + u64::from(hand[0].proposals)
            + u64::from(hand[1].proposals);
        range.skip += span;
        for b in &mut hand {
            b.skip += span;
        }
        (range, hand)
    }

    /// Two fresh estimates conditioned on all earlier public actions.
    pub fn line_price_twice(
        &self,
        node: usize,
        combo: u16,
        cancel: &AtomicBool,
    ) -> Result<Option<[Prices; 2]>, String> {
        self.pair(node, combo, cancel, true)
    }

    /// Hold the actor's physical pair fixed and price all moves twice.
    /// Repeated calls give the same two samples. Always inspect effective
    /// support and fallback counts before interpreting a close comparison.
    pub fn price_twice(
        &self,
        node: usize,
        combo: u16,
        cancel: &AtomicBool,
    ) -> Result<Option<[Prices; 2]>, String> {
        self.pair(node, combo, cancel, false)
    }
    fn pair(
        &self,
        node: usize,
        combo: u16,
        cancel: &AtomicBool,
        focus: bool,
    ) -> Result<Option<[Prices; 2]>, String> {
        let [first, next] = if focus {
            self.line_budgets().1
        } else {
            self.budgets().hand
        };
        let price = |o| {
            if focus {
                self.line_prices(node, Some(combo), o, cancel)
            } else {
                self.prices(node, Some(combo), o, cancel)
            }
        };
        let Some(a) = price(first)? else {
            return Ok(None);
        };
        let Some(b) = price(next)? else {
            return Ok(None);
        };
        Ok(Some([a, b]))
    }
}
