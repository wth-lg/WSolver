mod checkpoint;

use super::{
    CANCELLED, Layout, Method, Mode, Progress, Rake, RakedProgress, Reports, Spot, Stop, Trainer,
};
use crate::postflop::update::Schedule;
use chop_solver::solve::{ComboReport, NodeReport};
use std::{
    ops::ControlFlow,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub(super) struct Run<M = Method> {
    pub method: M,
    pub cap: u32,
    pub target: f32,
}

impl Run {
    fn check_limits(self, horizon: u32, completed: u32) -> Result<(), String> {
        if !(1..=100_000).contains(&self.cap) || completed > self.cap {
            return Err(
                "max_iterations must be 1 to 100000 and cannot undo completed rounds".into(),
            );
        }
        if matches!(
            self.method,
            Method::Standard(Schedule::Hs15 | Schedule::Hs30)
        ) && self.cap != horizon
        {
            return Err("HS requires the original max_iterations horizon".into());
        }
        if !self.target.is_finite() || self.target < 0. {
            return Err("target_exploitability must be a finite nonnegative number".into());
        }
        Ok(())
    }
}

impl<M> Run<M> {
    pub(super) fn stop(self, p: RakedProgress) -> Option<Stop> {
        if p.mean_gain_pct <= f64::from(self.target) {
            Some(Stop::Target)
        } else if p.iterations == self.cap {
            Some(Stop::Iterations)
        } else {
            None
        }
    }
}

/// Why a call to [Session::advance] returned a complete profile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SessionStop {
    /// The callback requested a pause before the target or round limit.
    Paused,
    /// A target or round limit can be revisited. A deadline is final.
    Stopped(Stop),
}

/// A borrowed opening-street report. The layout retains the original settings
/// and may contain rescaled ranges. Use the limits here and the original
/// weights in [Self::nodes] for this measurement.
#[derive(Debug)]
pub struct Measurement<'a> {
    pub stopped: SessionStop,
    pub progress: RakedProgress,
    pub max_iterations: u32,
    pub target_exploitability: f32,
    pub method: Method,
    pub rake: Rake,
    pub requested: Mode,
    pub storage: Mode,
    pub layout: &'a Layout,
    /// Same action-major order as [super::Outcome::root_policy].
    pub root_policy: &'a [f32],
    /// Same order, units and reach conventions as [super::ReportedOutcome::nodes].
    pub nodes: &'a [NodeReport],
    /// Actual learned arrays, including any predictor.
    pub payload_bytes: usize,
    /// Logical peak including both report buffers.
    pub estimated_bytes: usize,
}

/// One live Compact training state. Retains the private pool when needed,
/// all learned rows, scratch and the same two report buffers as
/// [Trainer::run_with_reports]. Dropping the session releases them.
/// Use [Self::write_checkpoint] to continue eligible sessions after a
/// restart. A saved measurement alone cannot continue training.
pub struct Session {
    trainer: Trainer,
    checkpoint_source: Option<u64>,
    reports: Reports,
    requested: Mode,
    run: Run,
    last: Option<(SessionStop, RakedProgress)>,
    active: Duration,
    closed: bool,
}

fn scheduled(round: u32) -> bool {
    round == 1 || round.is_multiple_of(10)
}

impl Session {
    /// Prepare once, including the combined memory preflight. Pass
    /// `Rake::default()` for ordinary Study. As in [Trainer::run_raked],
    /// the target measures permitted mean gain as a percentage of the pot.
    /// Variable fees carry no convergence guarantee.
    pub fn new(
        spot: Spot,
        requested: Mode,
        method: impl Into<Method>,
        rake: Rake,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let run = Run {
            method: method.into(),
            cap: spot.max_iterations,
            target: spot.target_exploitability,
        };
        let source = checkpoint::source(&spot, run.method);
        let mut trainer = Trainer::build(spot, cancel, requested)?;
        trainer.rake = rake;
        Self::start(trainer, source, requested, run, cancel)
    }

    fn start(
        mut trainer: Trainer,
        source: Option<u64>,
        requested: Mode,
        run: Run,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let reports = trainer.prepare_reports(run.method, cancel)?;
        trainer.normalize_reach()?;
        trainer.clock.check(cancel)?;
        Ok(Self {
            active: trainer.clock.start.elapsed(),
            trainer,
            checkpoint_source: source,
            reports,
            requested,
            run,
            last: None,
            closed: false,
        })
    }

    /// Same logical reservation as [Trainer::estimated_bytes_for] with reports.
    /// Pausing retains these buffers. The session adds only inline control state.
    pub fn estimated_bytes(&self) -> usize {
        self.trainer.estimated_bytes
    }

    // A deadline can publish the previous scheduled report while the sums
    // already contain part of a later update. Only open sessions are aligned.
    pub(crate) fn live_average(&self) -> Option<(&Trainer, u32)> {
        if self.closed || self.trainer.rake.enabled() {
            return None;
        }
        Some((&self.trainer, self.last?.1.iterations))
    }

    pub(crate) fn discard(&mut self) {
        self.closed = true;
        self.last = None;
    }

    pub(crate) fn report_bytes(&self) -> usize {
        self.trainer.report_bytes()
    }

    // Snapshot v2 accepts round one, tens and the current cap. If we extend
    // e.g. 13 to 23 and time out before 20, publish round 10, never relabel 13.
    // Just after committing 13, pending holds the previous complete report.
    // Protect it across the extension using the single output reservation.
    pub(crate) fn advance_navigation(
        &mut self,
        cap: u32,
        target: f32,
        cancel: &AtomicBool,
        regular: &mut Option<Progress>,
        mut notify: impl FnMut(Progress) -> ControlFlow<()>,
    ) -> Result<(SessionStop, Progress, Vec<NodeReport>), String> {
        if self.trainer.rake.enabled() {
            return Err("navigation requires an unraked session".into());
        }
        let run = self.request(cap, target, cancel)?;
        let mut backup = None;
        if let Some((_, prior)) = self.last
            && !scheduled(prior.iterations)
            && cap > prior.iterations
        {
            let previous = regular.ok_or("missing scheduled checkpoint")?;
            if f64::from(target) >= previous.exploitability_pct.min(prior.mean_gain_pct) {
                return Err(
                    "Keep this cap for an already met goal or extend with a tighter target.".into(),
                );
            }
            backup = Some((previous, copy_rows(&self.reports.pending)));
        }

        let measured = self.advance_checked(run, cancel, |p| {
            let p = Progress::unraked(p);
            if scheduled(p.iterations) {
                *regular = Some(p);
                backup = None;
            }
            notify(p)
        })?;
        let stop = measured.stopped;
        if let Some((previous, rows)) = backup {
            if stop == SessionStop::Stopped(Stop::Deadline) {
                return Ok((stop, previous, rows));
            }
            // Consecutive short extensions (e.g. 13 -> 15) still need round 10.
            self.reports.pending = rows;
        }
        self.navigation_report()
    }

    pub(crate) fn navigation_report(
        &self,
    ) -> Result<(SessionStop, Progress, Vec<NodeReport>), String> {
        let (stop, progress) = self.last.ok_or("missing compact measurement")?;
        let nodes = match stop {
            SessionStop::Paused => Vec::new(),
            SessionStop::Stopped(_) => copy_rows(&self.reports.completed),
        };
        Ok((stop, Progress::unraked(progress), nodes))
    }

    /// Total active wall time including setup, measurement and callbacks.
    /// Unlike the last progress timestamp this includes interrupted work.
    pub fn active_seconds(&self) -> f64 {
        self.active.as_secs_f64()
    }

    /// A hard cancel, execution failure or exhausted time budget is final.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Borrow the last publication without training or copying any rows.
    /// No result is available before measurement or after cancellation.
    pub fn latest(&self) -> Option<Measurement<'_>> {
        let (stopped, progress) = self.last?;
        let t = &self.trainer;
        Some(Measurement {
            stopped,
            progress,
            max_iterations: self.run.cap,
            target_exploitability: self.run.target,
            method: self.run.method,
            rake: t.rake,
            requested: self.requested,
            storage: t.storage_mode(),
            layout: &t.layout,
            root_policy: &t.root_policy,
            nodes: &self.reports.completed,
            payload_bytes: t.payload_bytes()
                + t.prediction
                    .as_ref()
                    .map_or(0, |p| size_of_val(p.as_slice())),
            estimated_bytes: t.estimated_bytes,
        })
    }

    /// Advance to an absolute round limit or target. HS-15 and HS-30 require
    /// the original limit because their discounts depend on it from round one.
    /// Other methods accept any valid limit at or beyond the measured round.
    /// Invalid limits leave the session untouched.
    ///
    /// Return `ControlFlow::Break(())` to pause after a new measurement
    /// (round one, every tenth, or the limit). Target and limit take precedence
    /// over pause. An already satisfied request returns without another callback.
    /// Hard cancellation discards the result. A deadline may return the previous
    /// complete report, but the session cannot run again.
    pub fn advance(
        &mut self,
        max_iterations: u32,
        target_exploitability: f32,
        cancel: &AtomicBool,
        notify: impl FnMut(RakedProgress) -> ControlFlow<()>,
    ) -> Result<Measurement<'_>, String> {
        let run = self.request(max_iterations, target_exploitability, cancel)?;
        self.advance_checked(run, cancel, notify)
    }

    fn request(
        &mut self,
        max_iterations: u32,
        target_exploitability: f32,
        cancel: &AtomicBool,
    ) -> Result<Run, String> {
        if cancel.load(Ordering::Relaxed) {
            self.discard();
            return Err(CANCELLED.into());
        }
        if self.closed {
            return Err("compact session is closed".into());
        }
        let run = Run {
            method: self.run.method,
            cap: max_iterations,
            target: target_exploitability,
        };
        run.check_limits(self.run.cap, self.last.map_or(0, |(_, p)| p.iterations))?;
        Ok(run)
    }

    fn advance_checked(
        &mut self,
        run: Run,
        cancel: &AtomicBool,
        notify: impl FnMut(RakedProgress) -> ControlFlow<()>,
    ) -> Result<Measurement<'_>, String> {
        // Fail closed even if a callback unwinds. A partial pass may already
        // have updated some learned rows, so it is never safe to retry it.
        self.closed = true;
        self.run = run;
        let prior = self.last.take().map(|(_, p)| p);
        self.trainer.clock.start = Instant::now() - self.active;
        let result = self.trainer.train(
            self.run,
            prior,
            cancel,
            notify,
            Some(super::Output::Street(&mut self.reports)),
        );
        self.active = self.trainer.clock.start.elapsed();
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        let (mut reason, progress) = result?;
        let expired = self.active_seconds() >= self.trainer.clock.limit;
        if expired && reason == SessionStop::Paused {
            reason = SessionStop::Stopped(Stop::Deadline);
        }
        self.closed = expired || reason == SessionStop::Stopped(Stop::Deadline);
        self.last = Some((reason, progress));
        Ok(self.latest().unwrap())
    }
}

fn copy_rows(nodes: &[NodeReport]) -> Vec<NodeReport> {
    nodes
        .iter()
        .map(|n| NodeReport {
            line: n.line.clone(),
            player: n.player,
            actions: n.actions.clone(),
            opponent_reach: n.opponent_reach,
            combos: n
                .combos
                .iter()
                .map(|h| ComboReport {
                    cards: h.cards.clone(),
                    weight: h.weight,
                    reach: h.reach,
                    strategy: h.strategy.clone(),
                    ev: h.ev.clone(),
                })
                .collect(),
        })
        .collect()
}

#[test]
fn extending_a_predictive_run_keeps_the_forecast_and_absolute_discounts() {
    use crate::postflop::update::Predictive::PdcfrPlus;
    let cancel = AtomicBool::new(false);
    let start = |cap| {
        let mut spot: Spot = crate::from_json(crate::DEMO.as_bytes()).unwrap();
        spot.max_iterations = cap;
        spot.target_exploitability = 0.;
        Session::new(spot, Mode::Physical, PdcfrPlus, Rake::default(), &cancel).unwrap()
    };
    let mut full = start(23);
    let mut split = start(13);
    let go = |_| ControlFlow::Continue(());
    full.advance(23, 0., &cancel, go).unwrap();
    split.advance(13, 0., &cancel, go).unwrap();
    let mut rounds = Vec::new();
    split
        .advance(23, 0., &cancel, |p| {
            rounds.push(p.iterations);
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(rounds, [20, 23]);
    assert_eq!(split.trainer.prediction, full.trainer.prediction);
    assert_eq!(split.trainer.regrets, full.trainer.regrets);
    assert_eq!(split.trainer.sums, full.trainer.sums);
    assert_eq!(
        split.latest().unwrap().root_policy,
        full.latest().unwrap().root_policy
    );
}
