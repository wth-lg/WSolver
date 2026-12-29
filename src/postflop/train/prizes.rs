//! Compact Hold’em with regular tournament prizes. Only OOP and IP act.
//! Their changes need not balance when other seats have prize equity.

use super::{
    CANCELLED, Clock, Layout, Method, Mode, NodeKind, Payoff, SessionStop, Spot, Stop, Trainer,
    Values, with_prediction,
};
use crate::icm::postflop::{
    Limits, Table,
    holdem::{Cache, Grid},
};
use chop_solver::solve::NodeReport;
use std::{cmp::Ordering::*, ops::ControlFlow, sync::atomic::AtomicBool};

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub method: Method,
    /// Requested runout sharing. Only suit maps preserving all locks are eligible.
    pub sharing: Mode,
    /// Stop at or below this absolute mean unilateral gain in prize units.
    pub target: f64,
}

/// Complete average profile, in OOP, IP order. Values are expected prize
/// changes from before funding the pot. Best responses obey each seat's
/// locks. This general-sum diagnostic carries no convergence guarantee.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub iterations: u32,
    pub seconds: f64,
    pub ev: [f64; 2],
    pub best_response_ev: [f64; 2],
    pub gain: [f64; 2],
    pub mean_gain: f64,
}

#[derive(Debug)]
pub struct Outcome {
    pub options: Options,
    /// The denomination and odd-chip rule used for every settlement.
    pub grid: Grid,
    pub storage: Mode,
    pub stopped: Stop,
    pub progress: Progress,
    /// Expected prizes of OOP and IP before any contributions.
    pub baseline: [f64; 2],
    pub layout: Layout,
    /// All opening decisions in layout.tree().decisions() order. Combos
    /// follow `layout.ranges()[player]`, actions follow the decision columns.
    /// Weight, own reach and strategies use Compact's usual f32 conventions.
    /// Only the EV fields are scaled. Use [Self::action_ev] for prize units.
    pub scaled_nodes: Vec<NodeReport>,
    /// Multiply each present action EV by this common f64 factor.
    pub prize_per_unit: f64,
    /// Logical peak across cache preparation and training with reports.
    pub estimated_bytes: usize,
}

impl Outcome {
    /// Conditional prize change from before funding, against compatible
    /// opponents on the average profile. Absent for an invalid index or
    /// no compatible opponent reach, even for a prescribed action.
    pub fn action_ev(&self, node: usize, hand: usize, column: usize) -> Option<f64> {
        let row = self.scaled_nodes.get(node)?.combos.get(hand)?;
        row.ev
            .get(column)?
            .map(|v| f64::from(v) * self.prize_per_unit)
    }
}

// Put even very small ladders on the same working scale. Leave room for
// counterfactual sums over hands, cards and every round of regret updates.
pub(super) const MAGNITUDE: f64 = 65536.;

fn prices(
    layout: &Layout,
    cache: &Cache<'_>,
    clock: &Clock,
    cancel: &AtomicBool,
) -> Result<(Vec<[Payoff; 2]>, f64), String> {
    let mut rows = Vec::with_capacity(layout.nodes().len());
    let mut peak = 0_f64;
    for (i, node) in layout.nodes().iter().enumerate() {
        clock.check(cancel)?;
        let mut price = |seat: usize, order| {
            let change = cache.get(i, order).expect("cache built for this layout")[seat].change;
            peak = peak.max(change.abs());
            change
        };
        rows.push(std::array::from_fn(|seat| match node.kind {
            NodeKind::Fold { .. } => Payoff::Fold(price(seat, Equal)),
            NodeKind::Showdown { .. } => {
                let won = if seat == 0 { Greater } else { Less };
                Payoff::Showdown {
                    win: price(seat, won),
                    tie: price(seat, Equal),
                    loss: price(seat, won.reverse()),
                }
            }
            _ => Payoff::Fold(0.), // Only terminal indices are read.
        }));
    }
    let unit = if peak == 0. { 1. } else { peak / MAGNITUDE };
    let scale = |p: &mut f64| {
        let scaled = *p / unit;
        // Even a minimum positive prescribed reach must retain this price.
        if !scaled.is_finite() || (*p != 0. && (scaled * 1e-24) as f32 == 0.) {
            return Err("prize changes span too wide a range for Compact f32 training");
        }
        *p = scaled;
        Ok(())
    };
    for payoff in rows.iter_mut().flatten() {
        match payoff {
            Payoff::Fold(v) => scale(v)?,
            Payoff::Showdown { win, tie, loss } => {
                scale(win)?;
                scale(tie)?;
                scale(loss)?;
            }
        }
    }
    Ok((rows, unit))
}

fn restore(value: f64, unit: f64) -> Result<f64, &'static str> {
    let result = value * unit;
    if !result.is_finite() || (value != 0. && result == 0.) {
        return Err("prize result outside f64 range, rescale payouts");
    }
    Ok(result)
}

impl Progress {
    fn measured(v: Values, unit: f64) -> Result<Self, &'static str> {
        let pair = |[a, b]: [f64; 2]| Ok::<_, &'static str>([restore(a, unit)?, restore(b, unit)?]);
        Ok(Self {
            iterations: v.iterations,
            seconds: v.seconds,
            ev: pair(v.ev)?,
            best_response_ev: pair(v.best_response_ev)?,
            gain: pair(v.gain)?,
            mean_gain: restore((v.gain[0] + v.gain[1]) * 0.5, unit)?,
        })
    }
}

/// Train one unraked street start. The spot's pot and effective stack are
/// in big blinds and must match the funded table on the given grid.
/// [Options::target] replaces the spot's chip target. Turn off `root_values`.
/// All opening decisions are returned regardless of requested lines.
/// Progress is measured after round one, every ten rounds and at the cap.
///
/// Prices, sweep products and root aggregates use f64. Compact updates,
/// reach, chance sums and conditional rows use f32. Tiny action paths may
/// underflow and nearly equal values can round together. Compare the measured
/// gains with a tolerance appropriate to the prize scale. Setup counts
/// toward max_seconds. Cancellation discards all results and a timeout
/// returns only a completed measurement. Run off the UI thread.
///
/// The spot budget includes both report buffers, predictor if selected,
/// full board sweeps even for all-ins, and indexed payoff pairs. The scratch
/// cache has its own [Limits] within that budget. Same exclusions as
/// [Trainer::estimated_bytes], plus the caller's table.
///
/// ```
/// use wsolver::{icm::postflop::{Table, holdem::{Grid, OddTick}},
///     postflop::{prizes, sharing::Mode, update::Schedule}};
/// let table = Table::new(&[35, 40, 20], &[5, 5, 0], &[60., 40.])?;
/// let grid = Grid { ticks_per_bb: 1, odd_tick: OddTick::Oop };
/// let options = prizes::Options {
///     method: Schedule::Stock.into(), sharing: Mode::Physical, target: 0.01,
/// };
/// let spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
/// let result = prizes::solve(spot, &table, grid, options, &false.into(), |_| {})?;
/// // IP holds queens facing a pot bet. Folding costs about 2.83 prize units
/// // relative to the pre-hand baseline, including the chips already paid.
/// let facing = result.layout.tree().decision(&["bet:10"])?;
/// let fold = result.action_ev(facing.index, 0, facing.choice("fold")?.column).unwrap();
/// assert!((fold + 2.826156).abs() < 0.00001);
/// assert!(result.progress.mean_gain <= options.target);
/// # Ok::<(), String>(())
/// ```
pub fn solve(
    spot: Spot,
    table: &Table,
    grid: Grid,
    options: Options,
    cancel: &AtomicBool,
    mut notify: impl FnMut(Progress),
) -> Result<Outcome, String> {
    if !(options.target.is_finite() && options.target >= 0.) {
        return Err("expected a finite nonnegative mean gain target in prize units".into());
    }
    if spot.root_values {
        return Err("turn off root_values for Compact prize training".into());
    }
    let cap = spot.max_iterations;
    let (prepared, clock) = Trainer::prepare(spot, cancel, options.sharing)?;
    let layout = &prepared.layout;
    let size = prepared.sizing(layout.tree().spot().threads);
    let pay = layout.nodes().len() * size_of::<[Payoff; 2]>();
    let training = layout
        .with_reports(
            with_prediction(size.estimated_bytes, size.cells(), options.method),
            layout.report_bytes(),
        )
        .saturating_add(pay);
    let limit = layout.tree().spot().max_memory_mb << 20;
    if training > limit {
        return Err(format!(
            "compact prize training needs {training} bytes, above max_memory_mb"
        ));
    }
    let setup = size.prepared_bytes + pay;
    let limits = Limits {
        max_bytes: limit - setup,
        ..Limits::default()
    };
    let cache = table
        .holdem_cache(layout, grid, Default::default(), limits, cancel)?
        .ok_or(CANCELLED)?;
    clock.check(cancel)?;
    let estimated_bytes = training.max(setup + cache.cost().total_bytes);
    let (payoffs, unit) = prices(layout, &cache, &clock, cancel)?;
    drop(cache);
    let mut trainer = Trainer::allocate(prepared, clock, size, payoffs, cancel)?;
    let storage = trainer.storage_mode();
    let mut reports = trainer.prepare_reports(options.method, cancel)?;
    trainer.normalize_reach()?;
    let (reason, progress) = trainer.drive(
        (options.method, cap),
        None,
        cancel,
        Some(super::Output::Street(&mut reports)),
        |v| {
            let p = Progress::measured(v, unit)?;
            let stop = if p.mean_gain <= options.target {
                Some(Stop::Target)
            } else if p.iterations == cap {
                Some(Stop::Iterations)
            } else {
                None
            };
            Ok((p, stop))
        },
        |p| {
            notify(p);
            ControlFlow::Continue(())
        },
    )?;
    let SessionStop::Stopped(stopped) = reason else {
        unreachable!("one-shot run")
    };
    for node in &reports.completed {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        for v in node.combos.iter().flat_map(|h| h.ev.iter().flatten()) {
            restore(f64::from(*v), unit)?;
        }
    }
    Ok(Outcome {
        options,
        grid,
        storage,
        stopped,
        progress,
        layout: trainer.layout,
        baseline: std::array::from_fn(|i| table.baseline()[i].expected_prize),
        scaled_nodes: reports.completed,
        prize_per_unit: unit,
        estimated_bytes,
    })
}
