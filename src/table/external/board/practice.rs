//! Practice on a fixed policy. Choose questions before observing
//! either scoring block. Checks address sampling noise only.

use super::{Analysis, COMBOS, Figure, Fit, Reading};
use crate::{play::Random, table::external::Signal};
use std::sync::atomic::AtomicBool;

#[derive(Debug, PartialEq)]
pub struct Exercise<const N: usize = 5> {
    /// Proposal starts for selection, first scoring and second scoring.
    /// All three offsets are zero for a full price report.
    pub starts: [u64; 3],
    pub draws: u32,
    pub questions: [Question; N],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub hand: usize,
    pub probability: f64,
    /// Missing support leaves a question unscored. Never substitute
    /// a whole-range price or a different combination in this case.
    /// For an exhaustive comparison only the first slot is used.
    pub samples: [Option<Reading>; 2],
}

#[derive(Debug, PartialEq)]
pub struct Assessment {
    pub signal: Signal,
    pub other: usize,
    /// Chosen action less the comparison, in ticks.
    /// For full coverage both entries hold the same known gap.
    pub gaps: [Figure; 2],
}

impl Analysis {
    /// Reuse the complete prices of this decision. The seed changes
    /// only which hands appear. No second sample is needed.
    pub fn full_practice(
        &self,
        seed: u64,
        include: impl Fn(usize) -> bool,
    ) -> Result<Exercise, &'static str> {
        self.full_exercise(seed, include)
    }
    pub(super) fn full_exercise<const N: usize>(
        &self,
        seed: u64,
        include: impl Fn(usize) -> bool,
    ) -> Result<Exercise<N>, &'static str> {
        if !self.range.complete() {
            return Err("Choose a full report before practicing exact prices.");
        }
        let ids = self.select::<N>(seed, include)?;
        let questions = ids.map(|hand| {
            let value = self.hand(hand).unwrap();
            Question {
                hand,
                probability: value.probability,
                samples: [Some(value.clone()), None],
            }
        });
        Ok(Exercise {
            starts: [0; 3],
            draws: self.draws,
            questions,
        })
    }

    /// Sample from the remaining range after each pick. Repeated
    /// ranks with different suits are allowed on a public board.
    pub fn practice_five(&self, seed: u64) -> Result<[usize; 5], &'static str> {
        self.practice_matching(seed, |_| true)
    }

    /// Restrict the questions, preserving relative weights among
    /// matching hands. The predicate takes a physical combination.
    pub fn practice_matching(
        &self,
        seed: u64,
        include: impl Fn(usize) -> bool,
    ) -> Result<[usize; 5], &'static str> {
        self.select(seed, include)
    }

    fn select<const N: usize>(
        &self,
        seed: u64,
        include: impl Fn(usize) -> bool,
    ) -> Result<[usize; N], &'static str> {
        let mut rng = Random(seed);
        let mut weights = [0.; COMBOS];
        for (i, v) in self.hands() {
            if include(i) {
                weights[i] = v.probability;
            }
        }
        let mut hands = [0; N];
        for h in &mut hands {
            *h=rng.pick(weights.iter().copied()).map_err(|_|if N==1 {"No hand reached this selection. Choose an earlier move."}else{"Fewer than five hands reached this selection. Try a broader group or an earlier move."})?;
            weights[*h] = 0.;
        }
        Ok(hands)
    }
}

impl Fit {
    /// Practice uses offsets from 524288 onward after training. A
    /// round has a fixed stride even when changing the pricing budget.
    /// Other diagnostics must use separate draws.
    pub fn practice(
        &self,
        index: usize,
        round: u32,
        draws: u32,
        stop: &AtomicBool,
    ) -> Result<Option<Exercise>, String> {
        self.practice_matching(index, round, draws, stop, |_| true)
    }

    /// Draw only from the selected hands, then score against the
    /// original strategies and ranges. Question probabilities refer
    /// to the full range, before the filter and earlier picks.
    pub fn practice_matching(
        &self,
        index: usize,
        round: u32,
        draws: u32,
        stop: &AtomicBool,
        include: impl Fn(usize) -> bool,
    ) -> Result<Option<Exercise>, String> {
        self.exercise(index, round, draws, stop, include)
    }

    /// Select just one question, even in a range smaller than five.
    /// Reusing a round gives the first hand in the corresponding exercise.
    pub fn practice_one(
        &self,
        index: usize,
        round: u32,
        draws: u32,
        stop: &AtomicBool,
    ) -> Result<Option<Exercise<1>>, String> {
        self.exercise(index, round, draws, stop, |_| true)
    }

    fn exercise<const N: usize>(
        &self,
        index: usize,
        round: u32,
        draws: u32,
        stop: &AtomicBool,
        include: impl Fn(usize) -> bool,
    ) -> Result<Option<Exercise<N>>, String> {
        if !(256..=8192).contains(&draws) {
            return Err("Use 256 through 8192 draws per practice check.".into());
        }
        let base = 524_288 + u64::from(round) * 32_768;
        let starts = [base, base + 8192, base + 16384];
        if self
            .plan()
            .end()
            .saturating_add(starts[2] + u64::from(draws))
            > self.policy().board().proposals().end
        {
            return Err("This round exceeds the deal budget for this street.".into());
        }
        let Some(a) = self.analyze(index, base, draws.min(1024), stop)? else {
            return Ok(None);
        };
        let seed =
            self.policy().board().line().stream().0 ^ a.start ^ (index as u64).rotate_left(32);
        let ids = a.select(seed, include)?;
        let mut questions = ids.map(|hand| Question {
            hand,
            probability: a.hand(hand).unwrap().probability,
            samples: [None, None],
        });
        drop(a);
        for (i, &offset) in starts[1..].iter().enumerate() {
            let Some(prices) = self.analyze(index, offset, draws, stop)? else {
                return Ok(None);
            };
            for q in &mut questions {
                q.samples[i] = prices.hand(q.hand).cloned();
            }
        }
        Ok(Some(Exercise {
            starts: starts.map(|n| self.plan().end() + n),
            draws,
            questions,
        }))
    }
}

impl Question {
    pub fn complete(&self) -> bool {
        self.samples[0].as_ref().is_some_and(Reading::complete)
    }

    /// Prefer an alternative that clearly wins twice, then a close
    /// pairing, then the narrowest consistent advantage. This
    /// teaching rule only compares deals within a fixed strategy.
    pub fn assess(&self, chosen: usize) -> Result<Assessment, &'static str> {
        if let [Some(a), None] = &self.samples
            && a.complete()
        {
            let count = a.strategy().len();
            if chosen >= count {
                return Err("Choose an available move.");
            }
            let other = (0..count)
                .filter(|&i| i != chosen)
                .max_by(|&i, &j| {
                    a.price(i)
                        .unwrap()
                        .ticks
                        .total_cmp(&a.price(j).unwrap().ticks)
                        .then(j.cmp(&i))
                })
                .ok_or("No other move could be priced.")?;
            let gap = a
                .difference(chosen, other)
                .ok_or("Missing comparison price.")?;
            let signal = if gap.ticks > 0. {
                Signal::Ahead
            } else if gap.ticks < 0. {
                Signal::Behind
            } else {
                Signal::Close
            };
            return Ok(Assessment {
                signal,
                other,
                gaps: [gap; 2],
            });
        }
        let [Some(a), Some(b)] = &self.samples else {
            return Err("This hand did not appear in both checks.");
        };
        let count = a.strategy().len();
        if count < 2 || chosen >= count || count != b.strategy().len() {
            return Err("Choose a move available in both checks.");
        }
        let mut limited = a.effective().min(b.effective()) < 32.;
        let mut key = (3, f64::INFINITY);
        let mut result = None;
        for other in (0..count).filter(|&i| i != chosen) {
            let gaps = [a, b].map(|v| v.difference(chosen, other).unwrap());
            limited |= gaps.iter().any(|g| g.error.is_none());
            let (rank, signal) = if gaps
                .iter()
                .all(|g| g.error.is_some_and(|e| g.ticks < -2. * e))
            {
                (0, Signal::Behind)
            } else if gaps
                .iter()
                .all(|g| g.error.is_some_and(|e| g.ticks > 2. * e))
            {
                (2, Signal::Ahead)
            } else {
                (1, Signal::Close)
            };
            let score = (rank, gaps[0].ticks + gaps[1].ticks);
            if score < key {
                key = score;
                result = Some(Assessment {
                    signal,
                    other,
                    gaps,
                });
            }
        }
        let mut result = result.ok_or("No other move could be priced.")?;
        if limited {
            result.signal = Signal::Limited;
        }
        Ok(result)
    }
}
