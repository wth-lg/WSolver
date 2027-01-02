mod small;
use super::{AtomicBool, Game, Ordering, Precision, ThreadPool, evaluate::Walk};
use crate::{
    postflop::update::Method,
    table::{
        streets::Street,
        turn::{
            Evaluation, Options, Progress,
            train::{History, Rule, Tables, normalize},
        },
    },
};
use std::sync::Arc;

pub struct Solution {
    pub(super) game: Arc<Game>,
    pub(super) policy: Vec<f64>,
    pub(super) report: Evaluation,
    method: Method,
    rounds: u32,
    precision: Precision,
}

impl Solution {
    pub fn game(&self) -> &Arc<Game> {
        &self.game
    }
    pub fn strategy(&self) -> &[f64] {
        &self.policy
    }
    pub fn evaluation(&self) -> &Evaluation {
        &self.report
    }
    pub fn compact(&self) -> bool {
        self.precision != Precision::Double
    }
    pub fn precision(&self) -> Precision {
        self.precision
    }
    pub fn method(&self) -> Method {
        self.method
    }
    pub fn rounds(&self) -> u32 {
        self.rounds
    }
}

fn zeros<H: History>(n: usize) -> Result<Vec<H>, &'static str> {
    let mut out = Vec::new();
    out.try_reserve_exact(n)
        .map_err(|_| "Cannot reserve the flop training arrays.")?;
    out.resize(n, H::default());
    Ok(out)
}

impl Game {
    fn opening_average<H: History>(&self, sum: &[H], dst: &mut [f64]) {
        let first = self.layout.opening;
        H::expand(&sum[..first], &mut dst[..first]);
        for r in self.rows.iter().flatten() {
            normalize(&mut dst[r.cells.clone()], self.layout.hands[r.side]);
        }
    }

    fn average<H: History>(&self, sum: &[H], dst: &mut [f64], pool: &ThreadPool) {
        self.opening_average(sum, dst);
        for t in &self.turns.branches {
            let part = t.data.span.clone();
            t.data
                .plan
                .average(&sum[part.clone()], &mut dst[part], pool);
        }
        self.send_opening(dst);
    }

    // A checkpoint needs only the shared flop and one turn's average.
    // Leave the live strategy and the two cumulative tables untouched.
    fn checkpoint<H: History>(
        &self,
        walk: &mut Walk<'_>,
        sum: &[H],
        scratch: &mut [f64],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Option<Evaluation> {
        let (opening, later) = scratch.split_at_mut(self.layout.opening);
        self.opening_average(sum, opening);
        walk.measure_with(|w, s| {
            w.walk(s, opening, true, |e, b| {
                let span = b.data.span.clone();
                let block = &mut later[..span.len()];
                b.data.plan.average(&sum[span], block, pool);
                self.send_to(b, opening, block);
                e.pass(s, block, pool, stop, true)
            })
        })
    }

    /// Alternate full passes. Update turn and river rows after their own
    /// branch, but wait until every turn has contributed before updating
    /// the shared flop strategy. Measure only the reach-weighted average.
    pub fn train(
        self: &Arc<Self>,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        self.fit::<f64>(opts, pool, stop, progress)
    }

    /// Store regret and the accumulated strategy in f32. Evaluation
    /// still prices the actual returned profile with f64 arithmetic.
    pub fn train_compact(
        self: &Arc<Self>,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        self.fit::<f32>(opts, pool, stop, progress)
    }

    /// Choose the same storage mode used when checking the budget.
    pub fn train_in(
        self: &Arc<Self>,
        precision: Precision,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        match precision {
            Precision::Double => self.train(opts, pool, stop, progress),
            Precision::Compact => self.train_compact(opts, pool, stop, progress),
            Precision::Small => self.train_small(opts, pool, stop, progress),
        }
    }

    fn check_options(&self, opts: Options, precision: Precision) -> Result<(), &'static str> {
        if opts.rounds == 0 || opts.target.is_some_and(|v| !v.is_finite() || v < 0.) {
            return Err("Use a positive round count and a finite nonnegative target.");
        }
        if self.layout.training_bytes(precision) > opts.bytes {
            return Err("This flop exceeds the training memory budget.");
        }
        Ok(())
    }
    fn fit<H: History>(
        self: &Arc<Self>,
        opts: Options,
        pool: &ThreadPool,
        stop: &AtomicBool,
        mut progress: impl FnMut(Progress),
    ) -> Result<Option<Solution>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.check_options(opts, Precision::history(H::COMPACT))?;
        let mut walk = Walk::new(self, pool, stop);
        let mut current = self.uniform()?;
        let mut regret = zeros::<H>(self.layout.cells)?;
        let mut sum = zeros::<H>(self.layout.cells)?;
        let mut scratch = if opts.check_every > 0 && opts.check_every < opts.rounds {
            let largest = self
                .turns
                .branches
                .iter()
                .map(|b| b.data.span.len())
                .max()
                .unwrap();
            zeros(self.layout.opening + largest)?
        } else {
            Vec::new()
        };
        for round in 1..=opts.rounds {
            let rule = Rule::new(opts, round)?;
            for s in 0..2 {
                if !walk.pass(s, &mut current, false, |e, part, policy| {
                    Tables {
                        policy,
                        regret: &mut regret[part.clone()],
                        sum: &mut sum[part],
                    }
                    .advance(e, rule, s, pool)
                }) {
                    return Ok(None);
                }
                Tables {
                    policy: &mut current,
                    regret: &mut regret,
                    sum: &mut sum,
                }
                .step(
                    &self.rows,
                    self.layout.hands[s],
                    rule,
                    s,
                    Street::Flop,
                    &walk.opening,
                );
                self.send_opening(&mut current);
            }
            if round == opts.rounds
                || (opts.check_every > 0 && round.is_multiple_of(opts.check_every))
            {
                let result = if round == opts.rounds {
                    self.average(&sum, &mut current, pool);
                    walk.measure(&mut current)
                } else {
                    self.checkpoint(&mut walk, &sum, &mut scratch, pool, stop)
                };
                let Some(report) = result else {
                    return Ok(None);
                };
                let gap = report.gap();
                progress(Progress {
                    round,
                    gap: Some(gap),
                });
                if stop.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if round == opts.rounds || opts.target.is_some_and(|v| gap <= v) {
                    if round != opts.rounds {
                        self.average(&sum, &mut current, pool);
                    }
                    return Ok(Some(Solution {
                        game: self.clone(),
                        policy: current,
                        report,
                        method: opts.method,
                        rounds: round,
                        precision: Precision::history(H::COMPACT),
                    }));
                }
            } else {
                progress(Progress { round, gap: None });
            }
        }
        unreachable!("the last round returns a measured average")
    }
}
