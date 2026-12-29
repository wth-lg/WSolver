mod continuation;
mod estimate;
mod forced;
mod frequency;
pub use frequency::FrequencyReport;
pub mod inspect;
pub mod prizes;
mod report;
mod restrict;
mod session;
mod walk;
mod wide;
mod wop;

pub use continuation::{Continuation, ContinuationAction, ContinuationValues, Selection};
pub use estimate::{ChanceWork, CompactEstimate};
use forced::{Showdown, Tables};
pub use report::ReportedOutcome;
use report::{Output, Reports};
use session::Run;
pub use session::{Measurement, Session, SessionStop};

use super::{
    Layout, NodeKind, RakedProgress,
    locks::Fixed,
    sharing::{Mode, Plan},
    update::{self, Method},
};
use crate::{
    Spot, Stop,
    equity::{
        runouts::Runouts,
        sweep::{Board, Payoff},
    },
    navigation::restrict::Cuts,
    river::Rake,
};
use chop_solver::{
    cards::{card_name, parse_board},
    range::parse_range,
};
use std::{
    fmt::Write,
    ops::ControlFlow,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use walk::Pass;
pub use wide::WideStockPlan;
pub use wop::Trial;

#[cfg(test)]
use update::Schedule;

/// One complete average-profile measurement. All pairs are OOP, IP.
#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub iterations: u32,
    /// Wall seconds since setup began, at this measurement.
    pub seconds: f64,
    /// Net chips from the start of the spot. These sum to the starting pot.
    pub ev: [f64; 2],
    /// Best responses must obey each seat's own fixed policies.
    pub best_response_ev: [f64; 2],
    /// Chip improvements from deviating alone against the same average profile.
    pub gain: [f64; 2],
    /// Mean gain as a percentage of the starting pot. With locks this measures
    /// only permitted deviations, not unrestricted exploitability.
    pub exploitability_pct: f64,
}

impl Progress {
    fn unraked(p: RakedProgress) -> Self {
        Self {
            iterations: p.iterations,
            seconds: p.seconds,
            ev: p.ev,
            best_response_ev: p.best_response_ev,
            gain: p.gain,
            exploitability_pct: p.mean_gain_pct,
        }
    }
}

#[derive(Debug)]
pub struct Outcome<P = Progress> {
    pub stopped: Stop,
    pub progress: P,
    pub layout: Layout,
    /// One column per root choice in `layout.tree().decisions()[0]`, each in
    /// `layout.ranges()[0]` order. Unreachable rows have no effect on EV.
    pub root_policy: Vec<f32>,
    /// Logical peak for the selected method, including reports if requested.
    pub estimated_bytes: usize,
}

impl Outcome<RakedProgress> {
    fn unraked(self) -> Outcome {
        Outcome {
            stopped: self.stopped,
            progress: Progress::unraked(self.progress),
            layout: self.layout,
            root_policy: self.root_policy,
            estimated_bytes: self.estimated_bytes,
        }
    }
}

/// Alternating full-width CFR. Small forced showdowns count legal
/// completions once. River starts build one board on the calling thread.
/// Other games use a private pool for runouts and large chance branches.
/// Locks apply to starting-street decisions only. No prior actions or
/// reduced-precision storage. Use [Self::run_raked] for cash games.
pub struct Trainer {
    pool: Option<rayon::ThreadPool>,
    layout: Layout,
    sharing: Option<Plan>,
    runouts: Tables,
    rake: Rake,
    prices: Vec<[Payoff; 2]>,
    // Original weights until the optional snapshots are initialized,
    // then normalized in place for the traversal.
    initial: [Vec<f32>; 2],
    mass: f64,
    regrets: Vec<f32>,
    prediction: Option<Vec<f32>>,
    sums: Vec<f32>,
    scratch: Vec<f32>,
    chance_sums: Vec<f64>,
    paired: bool,
    // Enabled only by consuming, unraked one-shot entry points.
    guarded: bool,
    frequency: Option<frequency::Constraint>,
    root_policy: Vec<f32>,
    estimated_bytes: usize,
    limit_bytes: usize,
    clock: Clock,
}

/// Reusable Compact layout and optional suit plan. Builds no learned arrays,
/// traversal buffers, board sweeps, report rows or worker pool.
///
/// ```
/// use wsolver::postflop::{ChanceWork, Preflight, sharing::Mode, update::Predictive};
/// let spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
/// let plan = Preflight::new(spot, Mode::Suits, &false.into())?;
/// let quote = plan.estimate(Predictive::Half)?;
/// assert_eq!(quote.chance, ChanceWork::River);
/// assert_eq!(quote.storage, Mode::Physical);
/// assert_eq!(quote.live_bytes, quote.with_reports_bytes + quote.result_bytes);
/// # Ok::<(), String>(())
/// ```
pub struct Preflight {
    requested: Mode,
    layout: Layout,
    initial: [Vec<f32>; 2],
    sharing: Option<Plan>,
    plans: usize,
}

struct Values {
    iterations: u32,
    seconds: f64,
    ev: [f64; 2],
    best_response_ev: [f64; 2],
    gain: [f64; 2],
    expected_rake: f64,
}

struct Sizing {
    prepared_bytes: usize,
    root: usize,
    scratch: usize,
    chance_sums: usize,
    parallel: bool,
    payload: usize,
    estimated_bytes: usize,
}

impl Sizing {
    fn cells(&self) -> usize {
        self.payload / (2 * size_of::<f32>())
    }
}

impl Preflight {
    fn sizing(&self, threads: usize) -> Sizing {
        let layout = &self.layout;
        let sharing = &self.sharing;
        let ranges = layout.ranges();
        let widths = ranges.map(<[_]>::len);
        let root = widths[0] * layout.tree().decisions()[0].choices.len();
        let mut parallel = false;
        let scratch = walk::workspace(layout.nodes(), 0, widths, threads, &mut parallel)
            + widths[0].max(widths[1]);
        let chance_sums = if layout.locks.is_empty() {
            0
        } else {
            walk::chance_rows(layout.board().len(), threads) * widths[0].max(widths[1])
        };
        let size = layout.estimate();
        let sweep = if parallel {
            threads.min(walk::MAX_CARDS) * Board::SCRATCH_BYTES
                + size_of::<[f64; walk::MAX_CARDS]>()
        } else {
            Board::SCRATCH_BYTES
        };
        let payload = sharing
            .as_ref()
            .map_or(size.payload_bytes, Plan::payload_bytes);
        let prepared_bytes = sharing.as_ref().map_or(0, Plan::retained_bytes)
            + size.template_bytes
            + ranges.into_iter().map(size_of_val).sum::<usize>()
            + (widths[0] + widths[1]) * size_of::<f32>();
        let estimated_bytes = payload.saturating_add(
            prepared_bytes
                + self.plans
                + sweep
                + (root + scratch) * size_of::<f32>()
                + chance_sums * size_of::<f64>(),
        );
        Sizing {
            prepared_bytes,
            root,
            scratch,
            chance_sums,
            parallel,
            payload,
            estimated_bytes,
        }
    }
}

fn with_prediction(base: usize, cells: usize, method: impl Into<Trial>) -> usize {
    if method.into().predicts() {
        base.saturating_add(cells * size_of::<f32>())
    } else {
        base
    }
}

struct Clock {
    start: Instant,
    limit: f64,
}

const DEADLINE: &str = "time limit reached before a complete measurement";
const CANCELLED: &str = "postflop training cancelled";

impl Clock {
    fn check(&self, cancel: &AtomicBool) -> Result<(), &'static str> {
        if cancel.load(Ordering::Relaxed) {
            Err(CANCELLED)
        } else if self.start.elapsed().as_secs_f64() >= self.limit {
            Err(DEADLINE)
        } else {
            Ok(())
        }
    }
}

// Tree validation multiplies weights in f32. Rescale uniformly tiny ranges
// before that product, using the native parser's board and overwrite rules.
fn prepare(spot: &mut Spot) -> Result<[Vec<f32>; 2], String> {
    if spot.pot < 1e-6 {
        return Err("use a starting pot of at least 0.000001 chips".into());
    }
    if spot.board.len() + spot.oop_range.len() + spot.ip_range.len() > crate::MAX_INPUT_BYTES {
        return Err("board and ranges exceed 1 MiB".into());
    }
    let board = parse_board(&spot.board)?;
    let mut original = [Vec::new(), Vec::new()];
    let mut min_pair = 1_f64;
    for (weights, text) in original
        .iter_mut()
        .zip([&mut spot.oop_range, &mut spot.ip_range])
    {
        if !text.contains(':') {
            continue;
        }
        // The native parser drops zeros. Distinguish an explicit exclusion
        // from a nonzero decimal too small to survive parsing as f32.
        for (_, raw) in text.split(',').filter_map(|item| item.split_once(':')) {
            let mantissa = raw.split(['e', 'E']).next().unwrap();
            if raw.trim().parse::<f32>() == Ok(0.)
                && mantissa.bytes().any(|b| matches!(b, b'1'..=b'9'))
            {
                return Err("range weight is too small for f32, rescale the range".into());
            }
        }
        let hands = parse_range(text, &board)?;
        let max = hands.iter().map(|h| h.weight).fold(0., f32::max);
        let min = hands.iter().map(|h| h.weight).fold(max, f32::min);
        min_pair *= f64::from(min / max);
        if max < 1e-6 {
            // Division can lose a bit. Keep exact input weights for reports.
            *weights = hands.iter().map(|h| h.weight).collect();
            text.clear();
            for hand in hands {
                let [a, b] = hand.cards.map(card_name);
                write!(text, "{a}{b}:{},", hand.weight / max).unwrap();
            }
        }
    }
    // Bound every starting pair, even if the two minima block each other.
    // Each layout maximum is at least 1e-6, so layout products stay at
    // least ~1e-36. Square the old f32 limit in f64 to keep boundary inputs.
    if min_pair < f64::from(1e-12_f32).powi(2) {
        return Err("combined weight skew exceeds 1e24 across the two ranges".into());
    }
    Ok(original)
}

impl Trainer {
    /// Error returned when the time budget expires before any complete
    /// strategy measurement is available, including during setup.
    pub const UNMEASURED_DEADLINE: &'static str = DEADLINE;

    // The v2 reader must reconstruct the same scaled layout and original
    // weights without allocating a trainer or building runout tables.
    pub(crate) fn prepare_layout(
        spot: Spot,
        check: impl FnOnce() -> Result<(), &'static str>,
    ) -> Result<(Layout, [Vec<f32>; 2]), String> {
        Self::layout_with_cuts(spot, Cuts::NONE, check)
    }

    fn layout_with_cuts(
        mut spot: Spot,
        cuts: Cuts,
        check: impl FnOnce() -> Result<(), &'static str>,
    ) -> Result<(Layout, [Vec<f32>; 2]), String> {
        let mut initial = prepare(&mut spot)?;
        check()?;
        let layout = Layout::with_cuts(spot, cuts)?;
        for (weights, range) in initial.iter_mut().zip(layout.ranges()) {
            if weights.is_empty() {
                *weights = range.iter().map(|h| h.weight).collect();
            }
        }
        Ok((layout, initial))
    }

    pub(crate) fn normalize_weights(initial: &mut [Vec<f32>; 2]) {
        for weights in initial {
            let max = weights.iter().copied().fold(0., f32::max);
            for w in weights {
                *w /= max;
            }
        }
    }

    /// Compile a street start with pot >= 1e-6. The product of both seats'
    /// minimum positive weights relative to their respective maxima must be
    /// at least about 1e-24. This bounds starting weights, not later action
    /// probabilities. A range with maximum below 1e-6 is rescaled to unit
    /// maximum in the layout. Nonzero weights that parse as zero are rejected.
    ///
    /// Starting-street locks use exact navigation keys. A prescribed positive
    /// action must carry at least 1e-24 normalized single-seat reach when
    /// reached, or training fails. Free actions retain ordinary f32 precision.
    ///
    /// The time budget starts here (default 60 seconds, maximum 3600).
    /// Setup polls between phases. Runouts also poll cancellation between boards.
    pub fn new(spot: Spot, cancel: &AtomicBool) -> Result<Self, String> {
        Self::build(spot, cancel, Mode::Physical)
    }

    /// Like [Self::new], but train one public history per exact suit class of
    /// the board, both weighted ranges and all effective starting-street locks.
    /// Independent of Spot::isomorphism. With no interchangeable future cards
    /// the trainer uses physical storage.
    /// Grouping can affect rounding and the stopping round. Locked solves use
    /// f64 for chance sums while all learned arrays remain f32.
    pub fn with_suit_sharing(spot: Spot, cancel: &AtomicBool) -> Result<Self, String> {
        Self::build(spot, cancel, Mode::Suits)
    }

    fn prepare(spot: Spot, cancel: &AtomicBool, mode: Mode) -> Result<(Preflight, Clock), String> {
        Self::prepare_with_cuts(spot, cancel, mode, Cuts::NONE)
    }

    fn prepare_with_cuts(
        spot: Spot,
        cancel: &AtomicBool,
        mode: Mode,
        cuts: Cuts,
    ) -> Result<(Preflight, Clock), String> {
        Self::prepare_at(spot, cancel, mode, cuts, Instant::now())
    }

    fn prepare_at(
        spot: Spot,
        cancel: &AtomicBool,
        mode: Mode,
        cuts: Cuts,
        start: Instant,
    ) -> Result<(Preflight, Clock), String> {
        let clock = Clock {
            start,
            limit: spot.max_seconds.unwrap_or(60.),
        };
        if !(clock.limit > 0. && clock.limit <= 3600.) {
            return Err("max_seconds must be positive and at most 3600".into());
        }
        clock.check(cancel)?;
        let (layout, initial) = Self::layout_with_cuts(spot, cuts, || clock.check(cancel))?;
        clock.check(cancel)?;
        let sharing = if mode == Mode::Suits && layout.board().len() < 5 {
            let plan = Plan::new(&layout, mode)?;
            // Even a forced runout can share work with no learned cells.
            let chance = layout
                .nodes()
                .iter()
                .position(|n| matches!(n.kind, NodeKind::Chance { .. }));
            chance
                .filter(|&id| plan.root().edges(id).len() < 52 - layout.board().len())
                .map(|_| plan)
        } else {
            None
        };
        clock.check(cancel)?;
        let plans = Runouts::estimate(layout.board(), layout.ranges())?;
        Ok((
            Preflight {
                requested: mode,
                layout,
                initial,
                sharing,
                plans,
            },
            clock,
        ))
    }

    fn build(spot: Spot, cancel: &AtomicBool, mode: Mode) -> Result<Self, String> {
        let (prepared, clock) = Self::prepare(spot, cancel, mode)?;
        let size = prepared.sizing(prepared.layout.tree().spot().threads);
        Self::allocate(prepared, clock, size, Vec::new(), cancel)
    }

    fn allocate(
        prepared: Preflight,
        clock: Clock,
        size: Sizing,
        prices: Vec<[Payoff; 2]>,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        Self::allocate_inner(prepared, clock, size, prices, None, cancel)
    }

    fn allocate_inner(
        prepared: Preflight,
        clock: Clock,
        size: Sizing,
        prices: Vec<[Payoff; 2]>,
        grant: Option<&wide::Grant>,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let estimated_bytes = size.estimated_bytes;
        let Preflight {
            layout,
            initial,
            sharing,
            plans,
            ..
        } = prepared;
        let ranges = layout.ranges();
        let cells = size.cells();
        let spot = layout.tree().spot();
        let limit_bytes = grant.map_or(spot.max_memory_mb << 20, wide::Grant::bytes);
        if estimated_bytes > limit_bytes {
            return Err(format!(
                "compact training needs {estimated_bytes} bytes, above max_memory_mb"
            ));
        }
        clock.check(cancel)?;
        // Keep the v2 reservation even when no chance workers are needed.
        let (runouts, pool) = if prices.is_empty()
            && let Some(table) = Showdown::build(&layout, || clock.check(cancel))?
        {
            (Tables::Forced(table), None)
        } else if let Ok(river) = layout.board().try_into() {
            (Tables::Full(Runouts::river(river, ranges)?), None)
        } else {
            let mut seconds = spot.max_seconds;
            let pool = crate::pool(spot.threads, &mut seconds)?;
            let all = Runouts::build(
                layout.board(),
                ranges,
                &pool,
                plans,
                cancel,
                sharing.as_ref().and_then(Plan::symmetry),
            )?;
            (Tables::Full(all), size.parallel.then_some(pool))
        };
        clock.check(cancel)?;
        // After setup, spend only unused v2 board bytes on a second value lane.
        // Doubling the whole arena covers both root rows, every action column
        // and every parallel task. Policies and reaches still need only one copy.
        let paired = prices.is_empty()
            && matches!(&runouts, Tables::Full(all)
                if size.scratch * size_of::<f32>() + size.chance_sums * size_of::<f64>()
                    <= plans.saturating_sub(all.retained_bytes()));
        let lanes = if paired { 2 } else { 1 };
        let plane = || match grant {
            Some(_) => wide::plane(cells, &clock, cancel),
            None => Ok(vec![0.; cells]),
        };
        let trainer = Self {
            pool,
            layout,
            sharing,
            runouts,
            rake: Rake::default(),
            prices,
            initial,
            mass: 0.,
            estimated_bytes,
            limit_bytes,
            regrets: plane()?,
            prediction: None,
            sums: plane()?,
            clock,
            scratch: vec![0.; lanes * size.scratch],
            chance_sums: vec![0.; lanes * size.chance_sums],
            paired,
            guarded: false,
            frequency: None,
            root_policy: vec![0.; size.root],
        };
        trainer.clock.check(cancel)?;
        Ok(trainer)
    }

    /// Actual mode selected for this run, including zero-cell runouts.
    pub fn storage_mode(&self) -> Mode {
        if self.sharing.is_some() {
            Mode::Suits
        } else {
            Mode::Physical
        }
    }

    /// Combined bytes of the allocated regret and average strategy arrays.
    /// The layout estimate always describes the unshared physical game.
    pub fn payload_bytes(&self) -> usize {
        (self.regrets.len() + self.sums.len()) * size_of::<f32>()
    }

    /// Standard run without reports. Includes template, starting combos,
    /// plans, strategy arrays, root output, reach and traversal buffers
    /// including sweep scratch. Forced showdowns keep the full runout
    /// reservation so memory limits and saved estimates stay consistent.
    /// Excludes input/navigation, builder temporaries, thread and allocator overhead.
    pub fn estimated_bytes(&self) -> usize {
        self.estimated_bytes
    }

    /// Logical peak for the selected storage mode, method and optional reports.
    /// A predictive run adds one f32 per stored hand-action cell to the
    /// standard estimate. Same exclusions as [Self::estimated_bytes].
    pub fn estimated_bytes_for(&self, method: impl Into<Method>, reports: bool) -> usize {
        self.estimate_rule(Trial::Regular(method.into()), reports)
    }

    fn estimate_rule(&self, method: Trial, reports: bool) -> usize {
        let base = if reports {
            self.estimated_bytes_with_reports()
        } else {
            self.estimated_bytes()
        };
        with_prediction(base, self.regrets.len(), method)
    }

    fn prepare_run(
        &mut self,
        method: impl Into<Trial>,
        reports: bool,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.clock.check(cancel)?;
        let method = method.into();
        let bytes = self.estimate_rule(method, reports);
        if bytes > self.limit_bytes {
            let detail = if reports { " with reports" } else { "" };
            return Err(format!(
                "compact training{detail} needs {bytes} bytes, above max_memory_mb"
            ));
        }
        self.estimated_bytes = bytes;
        if method.predicts() {
            self.prediction = Some(vec![0.; self.regrets.len()]);
        }
        Ok(())
    }

    /// Accept a [schedule](update::Schedule) or a [local predictor](update::Predictive).
    /// Visit OOP then IP, using the updated policy immediately. Measure after
    /// round one, every ten rounds and the cap. On timeout return only the last
    /// measured root and progress, or an error if none exists. Cancellation
    /// discards the run. Callbacks run synchronously and should return promptly.
    /// Reject payout or gain discrepancies above 0.001% of the pot. This
    /// consistency check does not adjust the measured gap or stopping target.
    pub fn run(
        self,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress),
    ) -> Result<Outcome, String> {
        self.run_raked(Rake::default(), method, cancel, |p| {
            notify(Progress::unraked(p))
        })
        .map(Outcome::unraked)
    }

    /// One-shot unraked [Self::run] with fewer best-response checks.
    /// Training still visits both seats every round. At a scheduled check,
    /// OOP's gain alone can prove the target was missed. In that case skip
    /// IP's evaluation and the callback. Always check both seats at round
    /// one, multiples of 40 and the cap, or whenever the target is zero.
    ///
    /// Only a full check can reach the target. Each delivered measurement
    /// gets the usual validation. Skips reduce cross-seat checks and can
    /// leave an older complete measurement to return at a deadline.
    ///
    /// ```
    /// use wsolver::postflop::{Trainer, update::Schedule};
    /// let spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
    /// let cancel = &false.into();
    /// let result = Trainer::new(spot, cancel)?.run_guarded(Schedule::Stock, cancel, |_| {})?;
    /// assert!(result.progress.exploitability_pct.is_finite());
    /// # Ok::<(), String>(())
    /// ```
    pub fn run_guarded(
        mut self,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Outcome, String> {
        self.guarded = true;
        self.run(method, cancel, notify)
    }

    /// Like [Self::run], with [Rake] charged once on the matched pot at
    /// every fold or showdown. The starting pot is gross. The spot's
    /// `target_exploitability` sets the threshold for [RakedProgress::mean_gain_pct].
    /// Best responses respect locks. A variable fee makes this a general-sum
    /// diagnostic with no guarantee of convergence.
    pub fn run_raked(
        mut self,
        rake: Rake,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        notify: impl FnMut(RakedProgress),
    ) -> Result<Outcome<RakedProgress>, String> {
        self.rake = rake;
        let method = method.into();
        self.prepare_run(method, false, cancel)?;
        self.run_inner(method, cancel, notify, None)
    }

    fn normalize_reach(&mut self) -> Result<(), String> {
        Self::normalize_weights(&mut self.initial);
        let ranges = self.layout.ranges();
        let mut mass = 0.;
        for (a, &x) in ranges[0].iter().zip(&self.initial[0]) {
            for (b, &y) in ranges[1].iter().zip(&self.initial[1]) {
                if !a.overlaps(b) {
                    mass += f64::from(x) * f64::from(y);
                }
            }
        }
        if !mass.is_finite() || mass <= 0. {
            return Err("no compatible positive-weight hands".into());
        }
        self.mass = mass;
        Ok(())
    }

    fn run_inner(
        mut self,
        method: impl Into<Trial> + Copy,
        cancel: &AtomicBool,
        mut notify: impl FnMut(RakedProgress),
        reports: Option<Output<'_>>,
    ) -> Result<Outcome<RakedProgress>, String> {
        self.clock.check(cancel)?;
        self.normalize_reach()?;
        let spot = self.layout.tree().spot();
        let run = Run {
            method,
            cap: spot.max_iterations,
            target: spot.target_exploitability,
        };
        let (reason, progress) = self.train(
            run,
            None,
            cancel,
            |p| {
                notify(p);
                ControlFlow::Continue(())
            },
            reports,
        )?;
        let SessionStop::Stopped(stopped) = reason else {
            unreachable!("one-shot runs cannot pause")
        };
        Ok(Outcome {
            stopped,
            progress,
            layout: self.layout,
            root_policy: self.root_policy,
            estimated_bytes: self.estimated_bytes,
        })
    }

    fn train(
        &mut self,
        run: Run<impl Into<Trial> + Copy>,
        last: Option<RakedProgress>,
        cancel: &AtomicBool,
        notify: impl FnMut(RakedProgress) -> ControlFlow<()>,
        reports: Option<Output<'_>>,
    ) -> Result<(SessionStop, RakedProgress), String> {
        if let Some(p) = last
            && let Some(stop) = run.stop(p)
        {
            return Ok((SessionStop::Stopped(stop), p));
        }
        let pot = f64::from(self.layout.tree().spot().pot);
        self.drive(
            (run.method, run.cap),
            last.map(|p| (p.iterations, p)),
            cancel,
            reports,
            |v| {
                let progress = Self::progress(v, pot)?;
                Ok((progress, run.stop(progress)))
            },
            notify,
        )
    }

    fn progress(v: Values, pot: f64) -> Result<RakedProgress, &'static str> {
        let balance_residual = v.ev[0] + v.ev[1] + v.expected_rake - pot;
        if !balance_residual.is_finite() || balance_residual.abs() > 1e-5 * pot {
            return Err("profile payouts do not balance at f32 precision");
        }
        Ok(RakedProgress {
            iterations: v.iterations,
            seconds: v.seconds,
            ev: v.ev,
            best_response_ev: v.best_response_ev,
            gain: v.gain,
            expected_rake: v.expected_rake,
            balance_residual,
            mean_gain_pct: 50. * (v.gain[0] + v.gain[1]) / pot,
        })
    }

    fn publish(&mut self, reports: Option<&mut Output<'_>>) -> Result<(), &'static str> {
        let width = self.initial[0].len();
        let count = if self.root_policy.len() == width {
            0
        } else {
            self.root_policy.len()
        };
        update::policy(width, &self.sums[..count], &mut self.root_policy);
        if let Some(lock) = Fixed::at(&self.layout.locks, 0) {
            lock.apply(&mut self.root_policy, &self.initial[0], false)?;
        }
        if let Some(target) = &self.frequency {
            target.opening().project(&mut self.root_policy)?;
        }
        if let Some(staging) = reports {
            staging.commit();
        }
        Ok(())
    }

    // Commit the root policy and both seats' reports only after a complete
    // measurement. A timed-out partial pass never replaces the last one.
    fn drive<P: Copy>(
        &mut self,
        (method, cap): (impl Into<Trial>, u32),
        mut last: Option<(u32, P)>,
        cancel: &AtomicBool,
        mut reports: Option<Output<'_>>,
        measure: impl Fn(Values) -> Result<(P, Option<Stop>), &'static str>,
        mut notify: impl FnMut(P) -> ControlFlow<()>,
    ) -> Result<(SessionStop, P), String> {
        let method = method.into();
        let pool = self.pool.take();
        let mut stopped = SessionStop::Paused;
        for t in last.map_or(1, |(t, _)| t + 1)..=cap {
            let mut round = || self.round(t, method, cap, cancel, reports.as_mut());
            let step = match &pool {
                Some(pool) => pool.install(round),
                None => round(),
            };
            let measurement = match step {
                Ok(progress) => progress,
                Err(DEADLINE) if last.is_some() => {
                    stopped = SessionStop::Stopped(Stop::Deadline);
                    break;
                }
                Err(e) => return Err(e.into()),
            };
            if let Some(values) = measurement {
                let (progress, reason) = measure(values)?;
                self.publish(reports.as_mut())?;
                last = Some((t, progress));
                let pause = notify(progress).is_break();
                if cancel.load(Ordering::Relaxed) {
                    return Err(CANCELLED.into());
                }
                if let Some(stop) = reason {
                    stopped = SessionStop::Stopped(stop);
                    break;
                }
                if pause {
                    break;
                }
            }
        }
        self.pool = pool;
        Ok((stopped, last.ok_or(DEADLINE)?.1))
    }

    // Both kernels sum nonnegative local losses. Substitute zero for IP's
    // gain in the full gap, preserving the order and precision of operations.
    fn rules_out_target(&self, iterations: u32, cap: u32, oop_gain: f64) -> bool {
        let spot = self.layout.tree().spot();
        let target = f64::from(spot.target_exploitability);
        iterations != 1
            && iterations != cap
            && !iterations.is_multiple_of(40)
            && target > 0.
            && 50. * oop_gain / f64::from(spot.pot) > target
    }

    fn round(
        &mut self,
        iterations: u32,
        method: Trial,
        cap: u32,
        cancel: &AtomicBool,
        reports: Option<&mut Output<'_>>,
    ) -> Result<Option<Values>, &'static str> {
        let train = method.pass(iterations, cap)?;
        for hero in 0..2 {
            self.pass(hero, train, cancel, None)?;
        }
        let first = method.first_average();
        if iterations < first
            || (iterations != first && !iterations.is_multiple_of(10) && iterations != cap)
        {
            return Ok(None);
        }
        self.measure(iterations, cap, cancel, reports)
    }

    fn measure(
        &mut self,
        iterations: u32,
        cap: u32,
        cancel: &AtomicBool,
        mut reports: Option<&mut Output<'_>>,
    ) -> Result<Option<Values>, &'static str> {
        let mut ev = [0.; 2];
        let mut best_response_ev = [0.; 2];
        let mut gain = [0.; 2];
        let tolerance = 1e-5
            * if self.prices.is_empty() {
                f64::from(self.layout.tree().spot().pot)
            } else {
                prizes::MAGNITUDE
            };
        let mut expected_rake = 0.;
        for hero in 0..2 {
            let profile = self.pass(hero, Pass::Profile, cancel, reports.as_deref_mut())?;
            ev[hero] = profile.value;
            if let Some(best) = profile.paired_best {
                best_response_ev[hero] = best;
                gain[hero] = profile.weighted;
            } else {
                expected_rake += profile.weighted;
                let best = self.pass(hero, Pass::Best, cancel, reports.as_deref_mut())?;
                best_response_ev[hero] = best.value;
                gain[hero] = best.weighted;
            }
            let residual = best_response_ev[hero] - ev[hero] - gain[hero];
            if !residual.is_finite() || residual.abs() > tolerance {
                return Err("best-response and profile values disagree at f32 precision");
            }
            if self.guarded {
                // A finite residual also requires finite EVs and gain.
                if gain[hero] < 0. {
                    return Err("negative best-response gain");
                }
                if hero == 0 && self.rules_out_target(iterations, cap, gain[0]) {
                    self.clock.check(cancel)?;
                    return Ok(None);
                }
            }
        }
        self.clock.check(cancel)?;
        Ok(Some(Values {
            iterations,
            seconds: self.clock.start.elapsed().as_secs_f64(),
            ev,
            best_response_ev,
            gain,
            expected_rake,
        }))
    }
}

#[test]
fn guarded_checks_skip_misses_but_publish_the_full_cap() {
    let mut spot: Spot = crate::from_json(crate::DEMO.as_bytes()).unwrap();
    spot.target_exploitability = 1e-6;
    spot.max_iterations = 47;
    let cancel = &false.into();
    let mut fixed = Vec::new();
    let mut guarded = Vec::new();
    let a = Trainer::new(spot.clone(), cancel)
        .unwrap()
        .run(Schedule::Stock, cancel, |p| fixed.push(p.iterations))
        .unwrap();
    let b = Trainer::new(spot, cancel)
        .unwrap()
        .run_guarded(Schedule::Stock, cancel, |p| guarded.push(p.iterations))
        .unwrap();
    assert_eq!(fixed, [1, 10, 20, 30, 40, 47]);
    assert_eq!(guarded, [1, 40, 47]);
    assert_eq!(a.progress.gain, b.progress.gain);
    assert_eq!(a.root_policy, b.root_policy);
}

#[test]
fn flop_check_and_called_shove_use_different_pots_on_the_same_boards() {
    let mut spot: Spot = crate::from_json(include_bytes!("../../examples/flop.json")).unwrap();
    spot.max_iterations = 1;
    let cancel = AtomicBool::new(false);
    let report = Trainer::new(spot.clone(), &cancel)
        .unwrap()
        .run_with_reports(Schedule::Stock, &cancel, |_| {})
        .unwrap();
    let rake = Rake::new(10., Some(2.)).unwrap();
    let cash = Trainer::new(spot, &cancel)
        .unwrap()
        .run_raked_with_reports(rake, Schedule::Stock, &cancel, |_| {})
        .unwrap();
    // At uniform play a check or fold costs the pot 1. Only a called
    // shove (one deal in four) reaches the cap of 2.
    assert_eq!(cash.outcome.progress.expected_rake, 1.25);
    assert!(cash.outcome.progress.balance_residual.abs() < 1e-5);
    for (hand, paid) in report.nodes[0].combos.iter().zip(&cash.nodes[0].combos) {
        let equity = match hand.cards.as_str() {
            "6h5h" => 63. / 990.,
            "7s7h" => 974. / 990.,
            _ => panic!("unexpected hand"),
        };
        // IP calls half the shoves. OOP wins the starting pot on a fold.
        assert!((hand.ev[0].unwrap() - 10. * equity).abs() < 1e-5);
        assert!((hand.ev[1].unwrap() - 15. * equity).abs() < 1e-5);
        assert!((paid.ev[0].unwrap() - 9. * equity).abs() < 1e-5);
        let shove = (9. + 28. * equity - 10.) / 2.;
        assert!((paid.ev[1].unwrap() - shove).abs() < 1e-5);
    }
}

#[test]
fn uniform_turn_shove_runs_out_before_each_response_is_measured() {
    let spot: Spot = crate::from_json(
        br#"{
        "board":"Ah Ad Ac As","pot":44,"stack":44,
        "oop_range":"KhKd","ip_range":"QcQd",
        "turn":{"bet":[],"allin":true},"turn_ip":{"bet":[],"allin":false},
        "river":{"bet":[],"allin":false},
        "max_iterations":1,"target_exploitability":0
    }"#,
    )
    .unwrap();
    let cancel = AtomicBool::new(false);
    let result = Trainer::new(spot, &cancel)
        .unwrap()
        .run(Schedule::Stock, &cancel, |_| {})
        .unwrap();
    // Two of 44 rivers split. OOP earns 43 on check, 44 on a fold and 85
    // on a call. IP can always fold to the shove, but cannot see the river.
    assert_eq!(result.stopped, Stop::Iterations);
    assert_eq!(result.root_policy, [0.5, 0.5]);
    assert_eq!(result.progress.ev, [53.75, -9.75]);
    assert_eq!(result.progress.best_response_ev, [64.5, 0.5]);
    assert_eq!(result.progress.gain, [10.75, 10.25]);
}

#[test]
fn shared_flop_restores_both_ranges_and_split_chance_gains() {
    let mut spot: Spot = crate::from_json(include_bytes!("../../examples/flop.json")).unwrap();
    spot.board = "Qs9s4s".into();
    spot.oop_range = "AA:0.5,JTs".into();
    spot.ip_range = "KQs,KK".into();
    spot.river.bet.push(50.);
    spot.turn = Some(spot.river.clone());
    spot.threads = 2;
    spot.max_iterations = 3;
    spot.target_exploitability = 0.;
    let cancel = AtomicBool::new(false);
    let physical = Trainer::new(spot.clone(), &cancel).unwrap();
    let shared = Trainer::with_suit_sharing(spot, &cancel).unwrap();
    let Tables::Full(plans) = &shared.runouts else {
        panic!("the river still has betting decisions");
    };
    // Monotone flop, three interchangeable suits, reversed final sets counted once.
    assert_eq!(plans.plan_count(), 1 + 23 + 422);
    assert!(shared.payload_bytes() < physical.payload_bytes());
    let solve = |t: Trainer| t.run(Schedule::Stock, &cancel, |_| {}).unwrap();
    let (a, b) = (solve(physical), solve(shared));
    for seat in 0..2 {
        assert!((a.progress.ev[seat] - b.progress.ev[seat]).abs() < 1e-5);
        assert!((a.progress.gain[seat] - b.progress.gain[seat]).abs() < 1e-5);
    }
    for (x, y) in a.root_policy.iter().zip(b.root_policy) {
        assert!((x - y).abs() < 1e-5);
    }
}
