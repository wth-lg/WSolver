use super::{
    Game, Method, Play, Profile, State, Sweep, TrainCost, check, normalize, probabilities,
};
use crate::three::Values;
use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub method: Method,
    /// Also the fixed horizon for hyperparameter schedules.
    pub rounds: u32,
    pub workers: usize,
    pub memory_mib: usize,
    /// Target for the largest individual gain in percent of the starting
    /// pot. Zero disables early stopping on quality.
    pub target_pct: f64,
    /// Measure after the first round, on these multiples and at the end.
    pub check_every: u32,
    /// Soft training limit. Always complete one round and its measurement.
    /// Ranking and preparation of the immutable game are separate.
    pub time_limit: Option<Duration>,
}

#[derive(Clone, Copy, Debug)]
pub struct Measurement {
    pub round: u32,
    pub elapsed: Duration,
    pub values: [Values; 3],
    pub worst_pct: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Target,
    Rounds,
    Time,
}

pub struct Solution {
    pub profile: Profile,
    /// Measurement for the returned average. Earlier wins on a tie.
    pub kept: Measurement,
    /// Final measurement, which can be worse in three-player games.
    pub last: Measurement,
    pub checks: u32,
    pub workers: usize,
    pub stop: Stop,
}

impl Game {
    /// Includes a saved average. Visits bound the training and response
    /// passes, including one extra check for a time limit.
    pub fn solve_cost(&self, o: Options) -> Result<TrainCost, String> {
        if !o.target_pct.is_finite()
            || o.target_pct < 0.
            || !(1..=100_000).contains(&o.check_every)
            || o.time_limit.is_some_and(|t| t.is_zero())
        {
            return Err("use a finite nonnegative target, 1–100000 rounds per check and a positive time limit".into());
        }
        let mut cost = self.training_cost_with_workers(o.method, o.rounds, o.workers)?;
        cost.bytes += size_of::<Vec<f64>>() + self.stats().cells * size_of::<f64>();
        let checks = o.rounds.min(o.rounds / o.check_every + 2);
        cost.visits += u64::from(checks) * self.stats().visits;
        Ok(cost)
    }

    /// Keep the measured average with the smallest worst-seat gain. Each
    /// measurement includes a full unilateral response from every player.
    /// Cancellation discards the interrupted run. No equilibrium guarantee.
    pub fn solve(
        self,
        o: Options,
        cancel: &AtomicBool,
        mut report: impl FnMut(Measurement) + Send,
    ) -> Result<Solution, String> {
        check(cancel)?;
        let cost = self.solve_cost(o)?;
        cost.check(o.memory_mib)?;
        let start = Instant::now();
        let expired = || o.time_limit.is_some_and(|limit| start.elapsed() >= limit);
        let mut state = State::new(self.stats().cells, o.method);
        let mut saved = vec![0.; self.stats().cells];
        let sweep = Sweep::with_workers(&self, cancel, cost.workers)?;
        let mut work = sweep.workspace();
        let mut best: Option<Measurement> = None;
        let mut checks = 0;
        let (last, stop) = sweep.install(|| {
            for round in 1..=o.rounds {
                check(cancel)?;
                sweep.run(state.pass(o.method, round, o.rounds)?, &mut work)?;
                if round != 1
                    && round != o.rounds
                    && !round.is_multiple_of(o.check_every)
                    && !expired()
                {
                    continue;
                }
                sweep.run(Average(&state.sum), &mut work)?;
                let values = sweep.values(&work);
                let worst = values.iter().map(Values::gain).fold(0., f64::max);
                let worst_pct = 100. * worst / f64::from(self.tree().starting_pot());
                let current = Measurement {
                    round,
                    values,
                    worst_pct,
                    elapsed: start.elapsed(),
                };
                if best.is_none_or(|old| worst_pct < old.worst_pct) {
                    saved.copy_from_slice(&state.sum);
                    best = Some(current);
                }
                checks += 1;
                report(current);
                check(cancel)?;
                if o.target_pct > 0. && worst_pct <= o.target_pct {
                    return Ok((current, Stop::Target));
                }
                if round == o.rounds {
                    return Ok((current, Stop::Rounds));
                }
                if expired() {
                    return Ok((current, Stop::Time));
                }
            }
            unreachable!("a positive round count always ends with a measurement")
        })?;
        normalize(&self, 0, &mut saved, cancel)?;
        check(cancel)?;
        Ok(Solution {
            profile: Profile {
                game: self,
                policy: saved,
            },
            kept: best.unwrap(),
            last,
            checks,
            workers: cost.workers,
            stop,
        })
    }
}

// Normalize in the existing traversal scratch instead of allocating a
// complete candidate policy at each measurement.
struct Average<'a>(&'a [f64]);

impl Play for Average<'_> {
    const LEARN: bool = false;
    fn split(self, n: usize) -> (Self, Self) {
        let (a, b) = self.0.split_at(n);
        (Self(a), Self(b))
    }
    fn policy(&self, hands: usize, out: &mut [f64]) {
        out.copy_from_slice(self.0);
        probabilities(out, hands);
    }
    fn update(self, _: &[f64], _: &[f64], _: &[f64], _: &[f64]) {}
}
