//! Deterministic numerical ICM for a single tournament field.
//!
//! Implements Wataru Inariba's [DE-ICM](https://arxiv.org/html/2610.06028v1)
//! (sections 3–4 and Appendix C). We cache one shared polynomial per grid
//! point, then integrate seats independently in fixed grid order. This uses
//! O(M n + n m) storage and O(M n²) work for M nodes, n seats and m places.
//! Grid spacing is empirical. Tiny tail probabilities can lose relative
//! accuracy or underflow. Conservation checks cannot certify accuracy.
//!
//! ICM models equal skill using stacks alone. Its estimates cannot predict
//! actual tournament results. For small fields see [super::calculate].

use super::Player;
use rayon::{ThreadPool, ThreadPoolBuilder, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

pub const MAX_PLAYERS: usize = 1000;
pub const MAX_THREADS: usize = 8;
const STACK: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    /// Display label identifying the numerical method.
    pub method: &'static str,
    pub players: usize,
    pub places: usize,
    pub nodes: usize,
    /// One runs on the caller. Larger counts use a private pool.
    pub workers: usize,
    /// Upper bound on convolution and leave-one-out coefficient updates.
    /// Excludes exponentials, input sorting and result checks.
    pub max_updates: u64,
    /// Logical array payload including results and temporary storage.
    /// Excludes borrowed inputs, allocator overhead, stacks and Rayon internals.
    pub array_bytes: usize,
    /// Additional worker stack reservation requested from Rayon.
    pub stack_bytes: usize,
}

#[derive(Debug)]
pub struct Report {
    /// Input seat order. Each finish vector includes exactly the supplied
    /// places, first through last, including any explicitly listed zeros.
    pub players: Vec<Player>,
    pub estimate: Estimate,
    /// Largest absolute deviation from one across supplied place totals.
    pub max_column_error: f64,
}

/// Preflight without building the grid. Use 2–1000 positive normal stacks with a
/// largest-to-smallest ratio up to 1e9. List prizes highest first, one to
/// the field size. Each can be zero or between 1e-280 and 1e300 inclusive.
/// Omitted places pay zero. Request 1–8 workers, capped at the seat count.
pub fn estimate(stacks: &[f64], payouts: &[f64], threads: usize) -> Result<Estimate, String> {
    let n = stacks.len();
    let m = payouts.len();
    if !(2..=MAX_PLAYERS).contains(&n) || !(1..=n).contains(&m) {
        return Err("Use 2–1000 players and at least one prize, up to one per player.".into());
    }
    if !(1..=MAX_THREADS).contains(&threads) {
        return Err("Use 1–8 workers.".into());
    }
    if stacks.iter().any(|&s| !s.is_normal() || s <= 0.) {
        return Err("Use finite positive normal chip stacks.".into());
    }
    let max = stacks.iter().copied().fold(0., f64::max);
    if stacks.iter().any(|&s| max / s > 1e9) {
        return Err("The largest stack can be at most a billion times the smallest.".into());
    }
    if payouts
        .iter()
        .any(|&p| p != 0. && !(1e-280..=1e300).contains(&p))
        || payouts.windows(2).any(|p| p[0] < p[1])
    {
        return Err("List prizes highest first, each zero or between 1e-280 and 1e300.".into());
    }
    let nodes = match n {
        2..=50 => 250,
        51..=200 => 500,
        _ => 1000,
    };
    let workers = threads.min(n);
    // The dimension checks above also bound all products on 32-bit targets.
    let array_bytes = nodes * (size_of::<Point>() + (n + 1) * 8)
        + n * (size_of::<Player>() + m * 8)
        + (n + m) * 8;
    Ok(Estimate {
        method: "DE-ICM quadrature (f64)",
        players: n,
        places: m,
        nodes,
        workers,
        max_updates: nodes as u64 * (n * (n + 3) / 2 + n * n) as u64,
        array_bytes,
        stack_bytes: if workers == 1 { 0 } else { workers * STACK },
    })
}

/// Approximate finish probabilities and expected prizes in the supplied
/// units. See [estimate] for limits. Workers never share a floating-point
/// reduction. Cancellation returns `Ok(None)` without partial results.
pub fn calculate(
    stacks: &[f64],
    payouts: &[f64],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    let estimate = estimate(stacks, payouts, threads)?;
    let stopped = || cancel.load(Ordering::Relaxed);
    if stopped() {
        return Ok(None);
    }
    let pool = if estimate.workers > 1 {
        Some(
            ThreadPoolBuilder::new()
                .num_threads(estimate.workers)
                .stack_size(STACK)
                .build()
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let mut rates = stacks.to_vec();
    rates.sort_unstable_by(f64::total_cmp);
    let max = rates[rates.len() - 1];
    // Divide first so 20 times the largest stack need not fit in f64.
    let scale = |s: f64| (s / max) / 20.;
    for rate in &mut rates {
        *rate = scale(*rate);
    }
    // Fixed exp-exp grid from Appendix C, including the left endpoint.
    let h = (27.5 + 3.75) / estimate.nodes as f64;
    let mut grid = Vec::with_capacity(estimate.nodes);
    for i in 0..estimate.nodes {
        let x = -3.75 + i as f64 * h;
        let e = (-x).exp();
        let time = (x - e).exp();
        grid.push(Point {
            time,
            weight: h * time * (1. + e),
            coeff: vec![0.; stacks.len() + 1],
            lo: 0,
            hi: 0,
        });
    }
    if !visit(pool.as_ref(), &mut grid, |point| {
        if stopped() {
            return false;
        }
        point.product(&rates, payouts.len());
        true
    }) {
        return Ok(None);
    }
    let mut players = stacks
        .iter()
        .map(|&stack| Player {
            stack,
            finish: vec![0.; payouts.len()],
            expected_prize: 0.,
            prize_share: None,
        })
        .collect::<Vec<_>>();
    if !visit(pool.as_ref(), &mut players, |player| {
        let rate = scale(player.stack);
        for point in &grid {
            if stopped() {
                return false;
            }
            point.add(rate, &mut player.finish);
        }
        true
    }) {
        return Ok(None);
    }
    let total: f64 = payouts.iter().sum();
    let floor = if payouts.len() == stacks.len() {
        payouts[payouts.len() - 1]
    } else {
        0.
    };
    let mut columns = vec![0.; payouts.len()];
    for player in &mut players {
        if stopped() {
            return Ok(None);
        }
        let mut excess = 0.;
        for ((&p, &prize), sum) in player.finish.iter().zip(payouts).zip(&mut columns) {
            if !(0.0..=1.).contains(&p) {
                return Err("Invalid numerical finish probability.".into());
            }
            *sum += p;
            excess += p * (prize - floor);
        }
        player.expected_prize = floor + excess;
        player.prize_share = (total > 0.).then(|| player.expected_prize / total);
    }
    let max_column_error = columns
        .into_iter()
        .map(|s: f64| (s - 1.).abs())
        .fold(0., f64::max);
    if max_column_error > 1e-10 {
        return Err("Finish probabilities failed the mass check.".into());
    }
    Ok((!stopped()).then_some(Report {
        players,
        estimate,
        max_column_error,
    }))
}

fn visit<T: Send>(
    pool: Option<&ThreadPool>,
    rows: &mut [T],
    f: impl Fn(&mut T) -> bool + Sync + Send,
) -> bool {
    match pool {
        Some(pool) => pool.install(|| rows.par_iter_mut().all(f)),
        None => rows.iter_mut().all(f),
    }
}

struct Point {
    time: f64,
    weight: f64,
    coeff: Vec<f64>,
    lo: usize,
    hi: usize,
}

impl Point {
    // Count players whose exponential clocks have rung by this time.
    // Only an entirely forward node may truncate to the supplied places.
    fn product(&mut self, rates: &[f64], places: usize) {
        let c = &mut self.coeff;
        let n = rates.len();
        let end = if (-self.time * rates[n - 1]).exp() >= 0.5 {
            places - 1
        } else {
            n
        };
        c[0] = 1.;
        for (i, &rate) in rates.iter().enumerate() {
            let x = -self.time * rate;
            let q = x.exp();
            if q == 0. {
                // All remaining factors are z after exponential underflow.
                c.copy_within(..=i, n - i);
                c[..n - i].fill(0.);
                break;
            }
            let p = -x.exp_m1();
            for k in (1..=end.min(i + 1)).rev() {
                c[k] = q * c[k] + p * c[k - 1];
            }
            c[0] *= q;
        }
        // The clamp forces a zero carry wherever the full product is zero.
        self.lo = c.iter().position(|&v| v > 0.).unwrap_or(n);
        self.hi = c.iter().rposition(|&v| v > 0.).unwrap_or(0);
    }

    fn add(&self, rate: f64, finish: &mut [f64]) {
        if self.lo >= finish.len() {
            return;
        }
        let x = -self.time * rate;
        let q = x.exp();
        if q == 0. {
            return;
        }
        let p = -x.exp_m1();
        let w = self.weight * rate;
        let c = &self.coeff;
        // E[k] is q times the coefficient with this seat removed. Solve
        // from the end that makes the carry multiplier at most one.
        let mut carry = 0.;
        if q >= 0.5 {
            let ratio = p / q;
            // Forward subtraction already enforces the upper bound c[k].
            let end = finish.len().min(self.hi + 1);
            for k in self.lo..end {
                carry = (c[k] - ratio * carry).max(0.);
                finish[k] += w * carry;
            }
        } else {
            let ratio = q / p;
            for k in (self.lo..self.hi).rev() {
                carry = ((c[k + 1] - carry) * ratio).clamp(0., c[k]);
                if k < finish.len() {
                    finish[k] += w * carry;
                }
            }
        }
    }
}

#[test]
fn partial_ladder_matches_exact_in_seat_order() -> Result<(), String> {
    let stacks = [3., 91., 1., 3., 15.];
    let payouts = [60., 40., 0.];
    let exact = super::calculate(&stacks, &payouts)?;
    let field = calculate(&stacks, &payouts, 2, &AtomicBool::new(false))?.unwrap();
    assert_eq!(field.players.len(), stacks.len());
    for (row, reference) in field.players.iter().zip(exact.players()) {
        assert_eq!(row.stack, reference.stack);
        assert_eq!(row.finish.len(), payouts.len());
        for (a, b) in row.finish.iter().zip(&reference.finish) {
            assert!((a - b).abs() < 1e-12);
        }
        assert!((row.expected_prize - reference.expected_prize).abs() < 1e-10);
    }
    Ok(())
}
