use super::{Deals, Direct, Draws, Options, Reach, Sample};
use rayon::ThreadPool;
use std::sync::atomic::AtomicBool;

/// Both methods target the same folded and live ranges after an earlier
/// line. Use distinct intervals to compare fitted strategies on fresh deals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dealing {
    /// Drop a full deal when two private hands overlap.
    Reject,
    /// Draw from the remaining cards at each seat and correct the weights.
    Sequential,
}

pub(super) enum Feed {
    Whole(Draws),
    Conditional(Direct),
}

pub(super) enum Batch<'a> {
    Whole(Deals<'a>),
    Conditional(&'a Direct, usize),
}

impl Feed {
    pub fn new(q: &Reach, o: Options, how: Dealing) -> Result<Self, String> {
        if how == Dealing::Sequential && !q.steps().is_empty() {
            Ok(Self::Conditional(q.direct()?))
        } else {
            Ok(Self::Whole(q.draws(o.seed, o.start)?))
        }
    }

    pub fn take(
        &mut self,
        len: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Batch<'_>>, String> {
        match self {
            Self::Whole(d) => Ok(d.next_batch(len, pool, stop)?.map(Batch::Whole)),
            Self::Conditional(d) => Ok(Some(Batch::Conditional(d, len))),
        }
    }
}

impl Batch<'_> {
    pub fn len(&self) -> usize {
        match self {
            Self::Whole(b) => b.deals.len(),
            Self::Conditional(_, n) => *n,
        }
    }

    pub fn get(&self, i: usize, seed: u64, proposal: u64) -> Result<(Sample, f64), &'static str> {
        match self {
            Self::Whole(b) => Ok((b.deals[i], b.weights[i])),
            Self::Conditional(d, _) => {
                let a = d.draw(seed, proposal)?;
                Ok((a.deal, a.weight))
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Weights {
    total: f64,
    squares: f64,
}
impl Weights {
    pub fn add(&mut self, w: f64) {
        self.total += w;
        self.squares += w * w;
    }

    pub fn effective(lanes: &[Self], accepted: u64) -> f64 {
        let sum = lanes.iter().map(|w| w.total).sum::<f64>();
        let squares = lanes.iter().map(|w| w.squares).sum::<f64>();
        if squares > 0. {
            (sum * sum / squares).min(accepted as f64)
        } else {
            0.
        }
    }
}
