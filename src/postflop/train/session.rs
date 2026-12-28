use super::{CANCELLED, Layout, Method, Mode, Rake, RakedProgress, Reports, Spot, Stop, Trainer};
use crate::postflop::update::Schedule;
use chop_solver::solve::NodeReport;
use std::{
    ops::ControlFlow,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub(super) struct Run {
    pub method: Method,
    pub cap: u32,
    pub target: f32,
}

impl Run {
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
/// A saved measurement alone cannot continue training.
pub struct Session {
    trainer: Trainer,
    reports: Reports,
    requested: Mode,
    run: Run,
    last: Option<(SessionStop, RakedProgress)>,
    active: Duration,
    closed: bool,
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
        let mut trainer = Trainer::build(spot, cancel, requested)?;
        trainer.rake = rake;
        let reports = trainer.prepare_reports(run.method, cancel)?;
        trainer.normalize_reach()?;
        trainer.clock.check(cancel)?;
        Ok(Self {
            active: trainer.clock.start.elapsed(),
            trainer,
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
        if cancel.load(Ordering::Relaxed) {
            self.closed = true;
            self.last = None;
            return Err(CANCELLED.into());
        }
        if self.closed {
            return Err("compact session is closed".into());
        }
        if !(1..=100_000).contains(&max_iterations)
            || self
                .last
                .is_some_and(|(_, p)| p.iterations > max_iterations)
        {
            return Err(
                "max_iterations must be 1 to 100000 and cannot undo completed rounds".into(),
            );
        }
        if matches!(
            self.run.method,
            Method::Standard(Schedule::Hs15 | Schedule::Hs30)
        ) && max_iterations != self.run.cap
        {
            return Err("HS requires the original max_iterations horizon".into());
        }
        if !target_exploitability.is_finite() || target_exploitability < 0. {
            return Err("target_exploitability must be a finite nonnegative number".into());
        }

        // Fail closed even if a callback unwinds. A partial pass may already
        // have updated some learned rows, so it is never safe to retry it.
        self.closed = true;
        self.run.cap = max_iterations;
        self.run.target = target_exploitability;
        let prior = self.last.take().map(|(_, p)| p);
        self.trainer.clock.start = Instant::now() - self.active;
        let result = self
            .trainer
            .train(self.run, prior, cancel, notify, Some(&mut self.reports));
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
