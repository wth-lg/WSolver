//! Independent pricing with one set of assignments shared across
//! actions. Workers calculate draws. Merge them in proposal order.

mod moments;
use super::{COMBOS, Card, Draw, Fit, Prices, Quote, plan::STACK};
use crate::table::Action;
pub use moments::Figure;
pub(super) use moments::Moments;
use moments::{K, N};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// One physical hand or the entire acting range. A range price
/// forces the same action with every hand, then resumes the policy.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Reading {
    /// Conditional fraction of the range represented by this hand.
    pub probability: f64,
    complete: bool,
    mix: [f64; K],
    len: usize,
    draws: u32,
    data: Moments,
}

impl Reading {
    pub fn strategy(&self) -> &[f64] {
        &self.mix[..self.len]
    }
    /// True after enumerating all public finishes and both private ranges.
    pub fn complete(&self) -> bool {
        self.complete
    }
    fn value(&self, i: usize, j: Option<usize>) -> Option<Figure> {
        let mut price = self.data.estimate(self.draws, i, j)?;
        // The distribution of possible outcomes still has variance.
        // There is no sampling error in the conditional mean.
        if self.complete {
            price.error = Some(0.);
        }
        Some(price)
    }
    /// Effective draws or runouts for the weighted mean, not hands or iterations.
    pub fn effective(&self) -> f64 {
        self.data.effective()
    }
    pub fn played(&self) -> Option<Figure> {
        self.value(1, None)
    }
    pub fn price(&self, i: usize) -> Option<Figure> {
        if i >= self.len {
            return None;
        }
        self.value(i + 2, None)
    }
    /// Price of i minus price of j on the same draws.
    pub fn difference(&self, i: usize, j: usize) -> Option<Figure> {
        if i >= self.len || j >= self.len {
            return None;
        }
        self.value(i + 2, Some(j + 2))
    }
}

/// One public decision after fitting.
#[derive(Debug, PartialEq)]
pub struct Analysis {
    pub index: usize,
    pub seat: usize,
    pub actions: Vec<Action>,
    /// First fresh proposal, or zero for exhaustive pricing.
    pub start: u64,
    /// Fresh proposals or public finishes before removing private hands.
    pub draws: u32,
    pub range: Reading,
    hands: Vec<Reading>,
}

impl Analysis {
    /// Only hands that reached the decision and had compatible draws.
    pub fn hand(&self, id: usize) -> Option<&Reading> {
        self.hands.get(id).filter(|r| r.probability > 0.)
    }
    pub fn hands(&self) -> impl Iterator<Item = (usize, &Reading)> {
        self.hands
            .iter()
            .enumerate()
            .filter(|(_, r)| r.probability > 0.)
    }
    fn add(&mut self, q: &Quote<'_>, prices: &Prices) {
        let mut range = [0.; N];
        let k = self.actions.len();
        let mut freq = [0.; K];
        for (h, (&own, &m)) in q.own().iter().zip(prices.mass()).enumerate() {
            if m == 0. || own == 0. {
                continue;
            }
            let mut x = [0.; N];
            x[0] = m;
            for j in 0..k {
                let p = self.hands[h].mix[j];
                x[j + 2] = prices.action(j).unwrap()[h];
                x[1] += p * x[j + 2];
                freq[j] += own * p * m;
            }
            self.hands[h].data.add(&x[..k + 2]);
            for (t, &v) in range.iter_mut().zip(&x) {
                *t += v * own;
            }
        }
        for (sum, v) in self.range.mix.iter_mut().zip(freq) {
            *sum += v;
        }
        self.range.data.add(&range[..k + 2]);
    }
}

impl Fit {
    /// Price one decision using proposals after training. The offset
    /// allows disjoint repeat checks on a frozen policy.
    pub fn analyze(
        &self,
        index: usize,
        offset: u64,
        draws: u32,
        stop: &AtomicBool,
    ) -> Result<Option<Analysis>, String> {
        let start = self.plan().end().saturating_add(offset);
        if !(1..=1_000_000).contains(&draws)
            || start.saturating_add(u64::from(draws)) > self.policy().board().proposals().end
        {
            return Err("Use 1–1000000 fresh draws within the sampling stream.".into());
        }
        self.price_set(index, start, draws, &[], stop)
    }

    /// Price the fitted strategy over all private hands and all possible
    /// checkdowns. Training and the earlier ranges are still approximate.
    pub fn price_all(&self, index: usize, stop: &AtomicBool) -> Result<Option<Analysis>, String> {
        let b = self.policy().board();
        if b.line.game.stacks.len() != 2 {
            return Err(
                "Full pricing needs exactly two seats dealt in, including any folds.".into(),
            );
        }
        let boards = b.checkdowns();
        self.price_set(index, 0, boards.len() as u32, &boards, stop)
    }

    fn price_set(
        &self,
        index: usize,
        start: u64,
        draws: u32,
        boards: &[[Card; 5]],
        stop: &AtomicBool,
    ) -> Result<Option<Analysis>, String> {
        let complete = !boards.is_empty();
        let cancelled = || stop.load(Ordering::Relaxed);
        if cancelled() {
            return Ok(None);
        }
        let q = self.policy().quote(index)?;
        let b = self.policy().board();
        let options = self.plan().config();
        let seat = q.pair[0];
        let len = q.node.choices().len();
        let base = Reading {
            len,
            draws,
            complete,
            ..Default::default()
        };
        let mut out = Analysis {
            index,
            seat,
            start,
            draws,
            range: Reading {
                probability: 1.,
                ..base.clone()
            },
            hands: vec![base; COMBOS],
            actions: q.node.choices().map(|x| x.0).collect(),
        };
        for (j, (_, child)) in q.node.choices().enumerate() {
            for (r, &v) in out.hands.iter_mut().zip(self.policy().probs(child.index())) {
                r.mix[j] = v;
            }
        }
        let fixed = b.policy_bytes() + size_of::<Reading>() * (COMBOS + 1) + (1 << 20);
        let lane = STACK + (128 << 10) + (b.scratch_len() + (len + 1) * COMBOS) * size_of::<f64>();
        let capacity = (options.max_memory_mb << 20).saturating_sub(fixed) / lane;
        let threads = capacity.min(options.threads).min(draws as usize);
        if threads == 0 {
            return Err("Use a larger memory limit to inspect this policy.".into());
        }
        if b.exact_river() {
            let (mut prices, mut work) = q.buffers()?;
            if let Some(&cards) = boards.first() {
                q.evaluate(&Draw::duel(q.pair, cards), &mut prices, &mut work);
            } else {
                q.fill(b.line.seed, start, &mut prices, &mut work)?;
            }
            out.add(&q, &prices);
            out.range.data.repeat_first(draws);
            for h in &mut out.hands {
                h.data.repeat_first(draws);
            }
            // Preserve the original floating-point addition order
            // for the small vector of overall action frequencies.
            let one = out.range.mix;
            for _ in 1..draws {
                for (s, v) in out.range.mix[..len].iter_mut().zip(one) {
                    *s += v;
                }
            }
        } else {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .stack_size(STACK)
                .build()
                .map_err(|e| e.to_string())?;
            let mut buffers = (0..threads)
                .map(|_| q.buffers())
                .collect::<Result<Vec<_>, _>>()?;
            for first in (0..draws as usize).step_by(threads) {
                if cancelled() {
                    return Ok(None);
                }
                let wave = &mut buffers[..threads.min(draws as usize - first)];
                pool.install(|| {
                    wave.par_iter_mut().enumerate().try_for_each(|(j, (p, w))| {
                        if complete {
                            q.evaluate(&Draw::duel(q.pair, boards[first + j]), p, w);
                            Ok(())
                        } else {
                            q.fill(b.line.seed, start + (first + j) as u64, p, w)
                        }
                    })
                })?;
                for (p, _) in wave {
                    out.add(&q, p);
                }
            }
        }
        if cancelled() {
            return Ok(None);
        }
        let total = out.range.data.mass();
        if !total.is_normal() {
            return Err("No compatible hands at this decision. Try an earlier action.".into());
        }
        for v in &mut out.range.mix {
            *v /= total;
        }
        for (r, &w) in out.hands.iter_mut().zip(q.own()) {
            r.probability = r.data.mass() * w / total;
        }
        Ok(Some(out))
    }
}
