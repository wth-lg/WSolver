use super::{Estimate, Offset, Prepared};
use std::sync::atomic::{AtomicBool, Ordering};

mod pass;
pub(super) mod prizes;
pub(super) mod train;
use pass::{Chips, Pass, Payoff, Utility};

/// Net values from the start of the game, in ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Value {
    pub ev: f64,
    pub best_response_ev: f64,
    /// Improvement from switching alone to the best response allowed by the locks.
    pub gain: f64,
}

#[derive(Debug, PartialEq)]
pub struct Report {
    /// OOP then IP. Each response holds the other seat's strategy fixed.
    pub seats: [Value; 2],
    /// Mean unilateral gain as a percentage of the starting pot.
    pub gap_pct: f64,
    rows: Vec<Metric>,
    values: Vec<f64>,
}

#[derive(Debug, PartialEq)]
struct Rows {
    rows: Vec<Metric>,
    values: Vec<f64>,
}

#[derive(Debug, PartialEq)]
pub struct Hand<'a> {
    /// Product of the actor's previous action probabilities.
    pub own_reach: f64,
    /// Joint mass of chance and the other player's actions. Very small
    /// masses can round to zero. Use action_ev to check support.
    pub counterfactual_reach: f64,
    /// Net ticks for each action followed by profile play, including actions
    /// with zero profile probability. None with zero counterfactual reach.
    pub action_ev: Option<&'a [f64]>,
    /// Index of the first optimal action given optimal future responses.
    /// None at a locked decision or with zero counterfactual reach.
    pub best_response: Option<usize>,
}

impl Hand<'_> {
    /// Joint probability of this betting line, hand and visible board.
    pub fn reach(&self) -> f64 {
        self.own_reach * self.counterfactual_reach
    }
}

impl Report {
    /// Use the global [super::Row::index] from the evaluated layout.
    pub fn row(&self, index: usize) -> Option<Hand<'_>> {
        hand(&self.rows, &self.values, index)
    }
}

fn hand<'a>(rows: &[Metric], values: &'a [f64], index: usize) -> Option<Hand<'a>> {
    let row = rows.get(index)?;
    let end = rows.get(index + 1).map_or(values.len(), |next| next.first);
    Some(Hand {
        own_reach: row.own,
        counterfactual_reach: row.mass / SCALE,
        action_ev: (row.mass > 0.).then(|| &values[row.first..end]),
        best_response: (row.mass > 0. && !row.locked()).then_some(row.best),
    })
}

// Exact common scaling leaves room for very small chance and policy weights.
const SCALE: f64 = f64::from_bits((1023 + 512) << 52);
const STACK: usize = 2 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Metric {
    first: usize,
    own: f64,
    mass: f64,
    best: usize,
}

impl Metric {
    // No legal pure action index can equal this sentinel. Reuse the
    // response slot so the unlocked layout costs exactly the same.
    const LOCKED: usize = usize::MAX;
    fn locked(&self) -> bool {
        self.best == Self::LOCKED
    }
}

pub(super) fn bytes(stats: &Estimate, worlds: usize) -> u64 {
    let fixed = size_of::<Report>() + stats.threads * STACK;
    let vectors = stats.depth.iter().sum::<usize>() as u64 * worlds as u64;
    fixed as u64
        + stats.rows as u64 * size_of::<Metric>() as u64
        + stats.cells as u64 * (2 * size_of::<f64>() + size_of::<Payoff>()) as u64
        + vectors * size_of::<f64>() as u64
}

pub(super) fn evaluate(
    game: &Prepared<'_>,
    policy: &[f64],
    cancel: &AtomicBool,
) -> Result<Option<Report>, String> {
    Ok(measure(game, policy, cancel, Chips)?.map(|(data, seats)| Report::new(game, data, seats)))
}

fn measure(
    game: &Prepared<'_>,
    policy: &[f64],
    cancel: &AtomicBool,
    utility: impl Utility,
) -> Result<Option<(Rows, [Value; 2])>, String> {
    let stats = game.stats();
    if policy.len() != stats.cells {
        return Err(format!(
            "Supply exactly {} action probabilities.",
            stats.cells
        ));
    }
    for b in game.nodes.iter().flatten() {
        let n = game.indexes[b.slot].groups.len();
        for p in policy[b.first.cell..][..n * b.width].chunks_exact(b.width) {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            if (p.len() == 1 && p[0] != 1.)
                || p.iter().any(|v| !(0.0..=1.0).contains(v))
                || (p.iter().sum::<f64>() - 1.).abs() > 1e-12
            {
                return Err(
                    "Each strategy row needs probabilities from zero to one summing to one.".into(),
                );
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    for (row, fixed) in game.locked() {
        if policy[row.cells] != *fixed {
            return Err("The supplied strategy changes a locked hand.".to_owned());
        }
    }
    let mut data = Rows::empty(stats);
    let result =
        pool(stats)?.install(|| Sweep::new(game, &mut data, cancel, utility).measure(policy));
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    Ok(Some((data, result?)))
}

fn pool(stats: Estimate) -> Result<rayon::ThreadPool, String> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(stats.threads)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())
}

fn gap(game: &Prepared<'_>, seats: [Value; 2]) -> f64 {
    50. * (seats[0].gain + seats[1].gain) / f64::from(game.tree().root().pot())
}

impl Rows {
    fn empty(stats: Estimate) -> Self {
        Self {
            rows: vec![Metric::default(); stats.rows],
            values: vec![0.; stats.cells],
        }
    }
}

impl Report {
    fn new(game: &Prepared<'_>, data: Rows, seats: [Value; 2]) -> Self {
        Self {
            seats,
            gap_pct: gap(game, seats),
            rows: data.rows,
            values: data.values,
        }
    }
}

struct Sweep<'a, U = Chips> {
    passes: [Pass<'a, U>; 2],
    buffers: [Vec<f64>; 2],
}

impl<'a, U: Utility> Sweep<'a, U> {
    fn new(
        game: &'a Prepared<'a>,
        report: &'a mut Rows,
        cancel: &'a AtomicBool,
        utility: U,
    ) -> Self {
        for (row, _) in game.locked() {
            report.rows[row.index].best = Metric::LOCKED;
        }
        let (left, right) = report.rows.split_at_mut(game.split.row);
        let (a, b) = report.values.split_at_mut(game.split.cell);
        Self {
            passes: [
                Pass::new(game, 0, Offset::default(), left, a, cancel, utility),
                Pass::new(game, 1, game.split, right, b, cancel, utility),
            ],
            buffers: game
                .stats()
                .depth
                .map(|n| vec![0.; n * game.deals.worlds().len()]),
        }
    }

    fn run(
        &mut self,
        policy: &[f64],
        discount: Option<train::Discount>,
    ) -> Result<(), &'static str> {
        let [oop, ip] = &mut self.passes;
        let [a, b] = &mut self.buffers;
        let (x, y) = rayon::join(
            || oop.run(policy, a, discount),
            || ip.run(policy, b, discount),
        );
        x?;
        y
    }

    fn measure(&mut self, policy: &[f64]) -> Result<[Value; 2], &'static str> {
        self.run(policy, None)?;
        Ok([self.passes[0].value()?, self.passes[1].value()?])
    }
}
