//! Weighted mean and paired sampling error for a fixed hand. These
//! errors do not include strategy training or omitted betting sizes.

use super::{ACTIONS, Pricing, Scenario};
use rayon::{ThreadPool, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

type Vector = [f64; ACTIONS];
type Matrix = [Vector; ACTIONS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    /// Whole-hand net ticks or a difference in ticks.
    pub mean: f64,
    /// Estimated Monte Carlo standard error, in the same units.
    pub error: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    len: usize,
    mean: Vector,
    covariance: Matrix,
    fallback: Vector,
    pub samples: usize,
    pub effective: f64,
    /// Mean weight. For comparisons across this player's hands in the
    /// same spot, this factor includes removal by the other seats.
    pub removal: f64,
}

impl Values {
    pub fn action(&self, i: usize) -> Option<Estimate> {
        if i >= self.len {
            return None;
        }
        Some(Estimate {
            mean: self.mean[i],
            error: self.covariance[i][i].max(0.).sqrt(),
        })
    }
    /// Conditional probability of using unobserved play later.
    pub fn fallback(&self, i: usize) -> Option<f64> {
        self.fallback[..self.len].get(i).copied()
    }
    /// Taking action a instead of b on the same deals.
    pub fn difference(&self, a: usize, b: usize) -> Option<Estimate> {
        if a >= self.len || b >= self.len {
            return None;
        }
        let mut c = [0.; ACTIONS];
        c[a] += 1.;
        c[b] -= 1.;
        Some(self.linear(c))
    }
    /// Change just the probabilities here. Both mixtures must be
    /// supplied in decision order and sum to one.
    pub fn change(&self, from: &[f64], to: &[f64]) -> Option<Estimate> {
        for s in [from, to] {
            if s.len() != self.len
                || s.iter().any(|&p| !(0. ..=1.).contains(&p))
                || (s.iter().sum::<f64>() - 1.).abs() > 1e-8
            {
                return None;
            }
        }
        let mut c = [0.; ACTIONS];
        for i in 0..self.len {
            c[i] = to[i] - from[i];
        }
        Some(self.linear(c))
    }
    fn linear(&self, c: Vector) -> Estimate {
        let mut mean = 0.;
        let mut var = 0.;
        for (i, &x) in c[..self.len].iter().enumerate() {
            mean += x * self.mean[i];
            for (j, &y) in c[..self.len].iter().enumerate() {
                var += x * self.covariance[i][j] * y;
            }
        }
        Estimate {
            mean,
            error: var.max(0.).sqrt(),
        }
    }
}

// Keep separate means under w and w². Centered products avoid
// catastrophic cancellation when a large payment is nearly constant.
#[derive(Default)]
struct Sums {
    weight: f64,
    square: f64,
    mean: Vector,
    center: Vector,
    moment: Matrix,
    fallback: Vector,
}
impl Sums {
    fn add(&mut self, d: Scenario) {
        let w = d.weight;
        let v = w * w;
        let k = v * (self.square / (v + self.square));
        self.weight += w;
        self.square += v;
        let mut delta = [0.; ACTIONS];
        for (i, p) in d.payoffs().iter().enumerate() {
            if p.fallback {
                self.fallback[i] += w;
            }
            let x = p.net as f64;
            self.mean[i] += (x - self.mean[i]) * (w / self.weight);
            delta[i] = x - self.center[i];
            self.center[i] += delta[i] * (v / self.square);
            for j in 0..=i {
                self.moment[i][j] += k * delta[i] * delta[j];
            }
        }
    }

    fn merge(&mut self, b: Self, len: usize) {
        let k = self.square * (b.square / (self.square + b.square));
        self.weight += b.weight;
        self.square += b.square;
        let mut delta = [0.; ACTIONS];
        for i in 0..len {
            self.fallback[i] += b.fallback[i];
            self.mean[i] += (b.mean[i] - self.mean[i]) * (b.weight / self.weight);
            delta[i] = b.center[i] - self.center[i];
            self.center[i] += delta[i] * (b.square / self.square);
            for j in 0..=i {
                self.moment[i][j] += b.moment[i][j] + k * delta[i] * delta[j];
            }
        }
    }

    fn finish(mut self, len: usize, samples: usize) -> Values {
        // n/(n-1) sum w²(x-mean)(y-mean) / (sum w)².
        let n = samples as f64;
        let square = self.weight * self.weight;
        for i in 0..len {
            self.fallback[i] /= self.weight;
            for j in 0..=i {
                let shift = (self.center[i] - self.mean[i]) * (self.center[j] - self.mean[j]);
                let v = (self.moment[i][j] + self.square * shift) / square * n / (n - 1.);
                self.moment[i][j] = v;
                self.moment[j][i] = v;
            }
        }
        Values {
            samples,
            len,
            mean: self.mean,
            covariance: self.moment,
            fallback: self.fallback,
            effective: (square / self.square).min(n),
            removal: self.weight / n,
        }
    }
}

impl Pricing<'_> {
    /// A fixed partition and reduction order preserve the result when
    /// changing worker counts. Use a fresh interval per estimate.
    pub fn estimate(
        &self,
        combo: u16,
        start: u64,
        count: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Values>, &'static str> {
        if !(2..=1_048_576).contains(&count)
            || start < self.profile.next()
            || start > (1 << 31) - count as u64
        {
            return Err("Use 2 to 1048576 fresh deals ending by proposal 2^31.");
        }
        let lanes = count.div_ceil(128).min(64);
        let mut parts: Vec<_> = (0..lanes).map(|_| Sums::default()).collect();
        pool.install(|| {
            parts.par_iter_mut().enumerate().try_for_each(|(i, s)| {
                for k in i * count / lanes..(i + 1) * count / lanes {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let draw = self.sample(combo, start + k as u64)?;
                    if !(draw.weight * draw.weight).is_normal() {
                        return Err("Weights too small for a reliable error estimate.");
                    }
                    s.add(draw);
                }
                Ok::<_, &'static str>(())
            })
        })?;
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = self.decision.actions.len();
        let mut total = Sums::default();
        for s in parts {
            total.merge(s, n);
        }
        Ok(Some(total.finish(n, count)))
    }
}
