use crate::three::physical::Storage;
pub(super) mod progress;

use super::{
    Cards, Game, Profile, check,
    layout::Map,
    sweep::{Footprint, Play, Sweep},
};
use crate::postflop::update::{Method, Prediction, Regret};
use std::sync::atomic::AtomicBool;

/// Cost of one fixed-length simultaneous run, including the compiled game.
/// Excludes Rust runtime and allocator overhead.
#[derive(Clone, Copy, Debug)]
pub struct TrainCost {
    /// Active traversal threads. Small river games stay on the caller.
    pub workers: usize,
    pub learned_bytes: usize,
    pub bytes: usize,
    /// Terminal deal visits for enumerated games, or private hand visits for rank scans.
    pub visits: u64,
}

impl<T: Storage> Game<T> {
    pub fn training_cost(&self, method: Method, rounds: u32) -> Result<TrainCost, String> {
        self.training_cost_with_workers(method, rounds, 1)
    }

    pub fn training_cost_with_workers(
        &self,
        method: Method,
        rounds: u32,
        workers: usize,
    ) -> Result<TrainCost, String> {
        TrainCost::quote(
            self.cards(),
            &self.map,
            self.retained_bytes,
            self.table.work(self.stats()),
            method,
            rounds,
            workers,
        )
    }

    /// Simultaneous, full-width CFR. In each pass the three players face
    /// each other's pre-update policies. Return their own-reach weighted
    /// averages. Use [Profile::evaluate] to measure unilateral gains.
    pub fn train(
        self,
        method: Method,
        rounds: u32,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Profile<T>, String> {
        self.train_with_workers(method, rounds, 1, memory_mib, cancel)
    }

    /// One private pool for the run. Card and action reductions use their
    /// original order, retaining the same sums at different worker counts.
    pub fn train_with_workers(
        self,
        method: Method,
        rounds: u32,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Profile<T>, String> {
        check(cancel)?;
        let cost = self.training_cost_with_workers(method, rounds, workers)?;
        cost.check(memory_mib)?;
        let mut state = State::new(self.stats().cells, method);
        let sweep = Sweep::with_workers(&self, cancel, cost.workers)?;
        let mut work = sweep.workspace();
        sweep.install(|| {
            for round in 1..=rounds {
                check(cancel)?;
                sweep.run(state.pass(method, round, rounds)?, &mut work)?;
            }
            Ok(())
        })?;
        normalize(&self, 0, &mut state.sum, cancel)?;
        check(cancel)?;
        Ok(Profile {
            game: self,
            policy: state.sum,
        })
    }
}

impl TrainCost {
    pub(super) fn quote(
        cards: &Cards,
        map: &Map,
        retained: usize,
        load: super::terminal::Load,
        method: Method,
        rounds: u32,
        workers: usize,
    ) -> Result<Self, String> {
        let sweep = Footprint::new(cards, map, workers, load)?;
        if !(1..=100_000).contains(&rounds) {
            return Err("use 1–100000 training rounds".into());
        }
        load.check()?;
        let count = if matches!(method, Method::Predictive(_)) {
            3
        } else {
            2
        };
        let learned_bytes = map.stats.cells * count * size_of::<f64>();
        let bytes = retained
            + learned_bytes
            + size_of::<State>()
            + sweep.bytes()
            + load.bytes(sweep.groups());
        Ok(TrainCost {
            workers: sweep.workers,
            learned_bytes,
            bytes,
            visits: load.visits * u64::from(rounds),
        })
    }

    // A full river can finish on a single lane even when the requested
    // stacks and scratch would exceed the budget. Include the saved policy
    // and the concrete game's retained bytes before choosing a pool size.
    pub(super) fn measured_quote(
        cards: &Cards,
        map: &Map,
        retained: usize,
        load: super::terminal::Load,
        o: super::Options,
    ) -> Result<Self, String> {
        let quote = |workers| {
            Self::quote(cards, map, retained, load, o.method, o.rounds, workers)?
                .measured(map.stats, o)
        };
        let mut best = quote(o.workers)?;
        if !load.by_hand || cards.start().len() != 5 || best.workers == 1 || best.fits(o.memory_mib)
        {
            return Ok(best);
        }
        let mut high = best.workers;
        best = quote(1)?;
        // Return the minimum requirement when even serial execution is too large.
        if !best.fits(o.memory_mib) {
            return Ok(best);
        }
        while best.workers + 1 < high {
            let workers = (best.workers + high) / 2;
            let trial = quote(workers)?;
            if trial.fits(o.memory_mib) {
                best = trial;
            } else {
                high = workers;
            }
        }
        Ok(best)
    }

    fn fits(&self, memory_mib: usize) -> bool {
        (1..=4096).contains(&memory_mib) && self.bytes <= memory_mib << 20
    }
    fn check(self, memory_mib: usize) -> Result<(), String> {
        if !self.fits(memory_mib) {
            return Err(format!(
                "training needs {} MiB. Use 1–4096 MiB or a smaller tree.",
                self.bytes.div_ceil(1 << 20)
            ));
        }
        Ok(())
    }
}

struct State {
    regret: Vec<f64>,
    sum: Vec<f64>,
    prediction: Vec<f64>,
}

impl State {
    fn new(cells: usize, method: Method) -> Self {
        let extra = if matches!(method, Method::Predictive(_)) {
            cells
        } else {
            0
        };
        Self {
            regret: vec![0.; cells],
            sum: vec![0.; cells],
            prediction: vec![0.; extra],
        }
    }

    fn pass(&mut self, method: Method, round: u32, horizon: u32) -> Result<Pass<'_>, String> {
        let weights = match method {
            Method::Standard(rule) => {
                let (regret, average) = rule.coefficients(round, horizon)?;
                Weights::Standard(regret, average)
            }
            Method::Predictive(rule) => Weights::Predictive(rule.weights(round)),
        };
        Ok(Pass {
            regret: &mut self.regret,
            sum: &mut self.sum,
            prediction: &mut self.prediction,
            weights,
        })
    }
}

#[derive(Clone, Copy)]
enum Weights {
    Standard(Regret<f64>, f64),
    Predictive(Prediction<f64>),
}

struct Pass<'a> {
    regret: &'a mut [f64],
    sum: &'a mut [f64],
    prediction: &'a mut [f64],
    weights: Weights,
}

impl Play for Pass<'_> {
    const LEARN: bool = true;
    fn split(self, n: usize) -> (Self, Self) {
        let (r0, r1) = self.regret.split_at_mut(n);
        let (s0, s1) = self.sum.split_at_mut(n);
        let (p0, p1) = self.prediction.split_at_mut(self.prediction.len().min(n));
        let weights = self.weights;
        (
            Self {
                regret: r0,
                sum: s0,
                prediction: p0,
                weights,
            },
            Self {
                regret: r1,
                sum: s1,
                prediction: p1,
                weights,
            },
        )
    }

    fn policy(&self, hands: usize, out: &mut [f64]) {
        let scores = if self.prediction.is_empty() {
            &self.regret
        } else {
            &self.prediction
        };
        out.copy_from_slice(scores);
        probabilities(out, hands);
    }

    fn update(self, own: &[f64], policy: &[f64], actions: &[f64], node: &[f64]) {
        let n = own.len();
        for col in (0..policy.len()).step_by(n) {
            for j in 0..n {
                let i = col + j;
                let delta = actions[i] - node[j];
                let r = self.regret[i];
                let average = match self.weights {
                    Weights::Standard(rule, avg) => {
                        self.regret[i] = match rule {
                            Regret::Clipped(keep) => (keep * r + delta).max(0.),
                            Regret::Signed { positive, negative } => {
                                let keep = if r > 0. { positive } else { negative };
                                keep * r + delta
                            }
                        };
                        avg
                    }
                    Weights::Predictive(w) => {
                        self.regret[i] = (w.observed * r + delta).max(0.);
                        self.prediction[i] = (w.next * self.regret[i] + w.lambda * delta).max(0.);
                        w.average
                    }
                };
                self.sum[i] = average * self.sum[i] + own[j] * policy[i];
            }
        }
    }
}

fn probabilities(data: &mut [f64], hands: usize) {
    let width = data.len() / hands;
    for h in 0..hands {
        let mut total = 0.;
        for a in 0..width {
            total += data[a * hands + h].max(0.);
        }
        for a in 0..width {
            let v = &mut data[a * hands + h];
            *v = if total > 0. {
                v.max(0.) / total
            } else {
                1. / width as f64
            };
        }
    }
}

// Reuse the sum buffer. An unplayed row falls back to uniform.
fn normalize<T: Storage>(
    game: &Game<T>,
    i: usize,
    data: &mut [f64],
    cancel: &AtomicBool,
) -> Result<(), String> {
    if data.is_empty() {
        return Ok(());
    }
    let b = game.map.blocks[i];
    for block in data.chunks_exact_mut(b.span) {
        check(cancel)?;
        if b.width > 1 {
            probabilities(&mut block[..b.local], b.local / b.width);
        }
        for child in b.first..b.first + b.width {
            let next = game.map.blocks[child];
            let end = next.offset + next.span * next.copies;
            normalize(game, child, &mut block[next.offset..end], cancel)?;
        }
    }
    if i == 0 {
        game.locks().distribute(data);
    }
    Ok(())
}
