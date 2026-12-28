mod checkpoint;

use super::{CompactInfo, Mode, Progress, Solved, TrainingMethod, Tree};
use crate::postflop::{
    Session, SessionStop,
    inspect::{Limits, Position, Revision, RiverLimits, RiverPrices, Step, TurnLimits, TurnPrices},
};
use std::{
    ops::ControlFlow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// A soft pause carries progress only. Only a solver stop yields a navigator.
#[derive(Debug)]
pub enum CompactStep {
    Paused(Progress),
    Solved(Box<Solved>),
}

/// One live, unraked Compact solve. Move it to a worker and keep it to
/// continue training. Drop it to release the trainer and its worker pool.
/// Each returned [Solved] is independent and cannot resume training on its own.
pub struct CompactSession {
    owner: Arc<()>,
    tree: Tree,
    session: Session,
    regular: Option<Progress>,
}

impl Tree {
    /// Like [Self::solve_compact], with reusable learned state and room for
    /// one independent set of opening-street reports. The combined logical
    /// peak must fit the spot's memory limit. Run setup and advances off the UI thread.
    pub fn compact_session(
        self,
        schedule: impl Into<TrainingMethod>,
        sharing: Mode,
        cancel: &AtomicBool,
    ) -> Result<CompactSession, String> {
        self.check_compact_input()?;
        let session = Session::new(
            self.spot.clone(),
            sharing,
            schedule,
            Default::default(),
            cancel,
        )?;
        self.attach(session)
    }

    fn attach(self, session: Session) -> Result<CompactSession, String> {
        let live = CompactSession {
            owner: Arc::new(()),
            tree: self,
            session,
            regular: None,
        };
        let bytes = live.estimated_bytes();
        if bytes > live.tree.spot.max_memory_mb << 20 {
            return Err(format!(
                "live Compact training with a navigator needs {bytes} bytes, above max_memory_mb"
            ));
        }
        Ok(live)
    }
}

impl CompactSession {
    /// The current measured policy, including a complete soft pause. A
    /// deadline can leave an older navigator usable after partial training,
    /// so closed sessions have no revision. Equal rounds in other sessions
    /// never match.
    pub fn revision(&self) -> Option<Revision> {
        let (_, iterations) = self.session.live_average()?;
        Some(Revision {
            owner: self.owner.clone(),
            iterations,
        })
    }

    /// Read a physical line from the same live average without solving or
    /// charging training time. Use a worker even when training is paused.
    /// Start with an empty line. Append the actor and exact action from
    /// a decision or a physical card from a chance result. Pop to go back.
    /// Cancel only this request with `cancel`. Keep the revision and path
    /// with the reply and discard it if either changes. A zero-reach action
    /// can be inspected, but only positive-probability deals can be followed.
    pub fn inspect(
        &self,
        revision: &Revision,
        line: &[Step],
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Position, &'static str> {
        self.measured(revision)?.inspect(line, limits, cancel)
    }

    /// Price every pure action for one physical hand at a river decision.
    /// Supply the exact [Self::inspect] line, acting seat (OOP 0, IP 1) and
    /// two distinct cards in either order. Use [Self::price_turn] for turn
    /// decisions. Only live, unraked chip averages are supported.
    ///
    /// Run on a worker. This shares the revision rules of [Self::inspect]
    /// and never advances the session or charges training time. Invalidate
    /// replies on session, revision, path or hand changes. Cancelling a
    /// query leaves the average available for another read.
    pub fn price_river(
        &self,
        revision: &Revision,
        line: &[Step],
        player: usize,
        cards: [chop_solver::cards::Card; 2],
        limits: RiverLimits,
        cancel: &AtomicBool,
    ) -> Result<RiverPrices, &'static str> {
        self.measured(revision)?
            .price_river(line, player, cards, limits, cancel)
    }

    /// Price all legal actions at a live turn decision for one physical holding.
    /// Pass the exact ordered [Self::inspect] line, actor (OOP 0, IP 1) and
    /// cards in either order. Includes every compatible river, also after
    /// called shoves. EVs are net chips from the start of this solve.
    ///
    /// A hand with zero own reach is priced counterfactually. Without a
    /// compatible opponent this returns an error. Only measured, live,
    /// unraked chip sessions qualify. As with [Self::price_river], run on
    /// a worker and discard replies on revision, line, actor or hand changes.
    /// Cancellation or exceeding a query limit returns no partial prices
    /// and leaves the session and its training clock unchanged.
    pub fn price_turn(
        &self,
        revision: &Revision,
        line: &[Step],
        player: usize,
        cards: [chop_solver::cards::Card; 2],
        limits: TurnLimits,
        cancel: &AtomicBool,
    ) -> Result<TurnPrices, &'static str> {
        self.measured(revision)?
            .price_turn(line, player, cards, limits, cancel)
    }

    fn measured(&self, revision: &Revision) -> Result<&super::Trainer, &'static str> {
        let (trainer, round) = self
            .session
            .live_average()
            .ok_or("no current live measurement")?;
        if !Arc::ptr_eq(&self.owner, &revision.owner) || round != revision.iterations() {
            return Err("stale live revision");
        }
        Ok(trainer)
    }

    /// Peak including the trainer and one owned set of report rows. Like
    /// [super::Trainer::estimated_bytes], excludes input, navigation metadata,
    /// builder temporaries, worker stacks and allocator overhead. Release the
    /// previous result before advancing or budget extra copies separately.
    pub fn estimated_bytes(&self) -> usize {
        self.session
            .estimated_bytes()
            .saturating_add(self.result_bytes())
    }

    /// Additional logical bytes per retained set of report rows.
    pub fn result_bytes(&self) -> usize {
        self.session.report_bytes()
    }

    /// Includes setup, training and callbacks through any interrupted work.
    /// Excludes idle time and copying the navigator's reports.
    pub fn active_seconds(&self) -> f64 {
        self.session.active_seconds()
    }

    /// True after cancellation, execution failure or an exhausted time budget.
    pub fn is_closed(&self) -> bool {
        self.session.is_closed()
    }

    /// Advance to an absolute round cap or a gap target in percent of the pot.
    /// Return `ControlFlow::Break(())` to pause at the next complete measurement.
    /// A real stop takes precedence. Hard cancellation discards live work.
    /// See [Session::advance] for validation and the fixed HS horizon.
    ///
    /// A cap outside round one and multiples of ten is a checkpoint only
    /// for that cap. To extend it, choose a target still unmet there and at
    /// the preceding scheduled round. A deadline returns the latest complete
    /// checkpoint valid under the requested cap. Use the returned tree's
    /// updated spot for [Solved::compact_snapshot] and [Tree::restore_compact].
    pub fn advance(
        &mut self,
        max_iterations: u32,
        target_exploitability: f32,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) -> ControlFlow<()>,
    ) -> Result<CompactStep, String> {
        let (stop, progress, nodes) = self.session.advance_navigation(
            max_iterations,
            target_exploitability,
            cancel,
            &mut self.regular,
            notify,
        )?;
        self.publish(stop, progress, nodes, cancel)
    }

    fn publish(
        &mut self,
        stop: SessionStop,
        progress: Progress,
        nodes: Vec<super::NodeReport>,
        cancel: &AtomicBool,
    ) -> Result<CompactStep, String> {
        let SessionStop::Stopped(stopped) = stop else {
            return Ok(CompactStep::Paused(progress));
        };
        let m = self.session.latest().ok_or("missing compact measurement")?;
        let physical = m.layout.estimate();
        let info = CompactInfo {
            schedule: m.method,
            requested: m.requested,
            storage: m.storage,
            payload_bytes: m.payload_bytes,
            physical_payload_bytes: m.method.learned_bytes(physical.payload_bytes)?,
            estimated_bytes: m.estimated_bytes,
            progress,
        };
        let mut tree = self.tree.clone();
        tree.spot.max_iterations = m.max_iterations;
        tree.spot.target_exploitability = m.target_exploitability;
        let result = tree
            .compact_result(info, physical.physical_nodes, stopped, nodes, cancel)
            .inspect_err(|_| self.session.discard())?;
        if cancel.load(Ordering::Relaxed) {
            self.session.discard();
            return Err("postflop training cancelled".into());
        }
        Ok(CompactStep::Solved(Box::new(result)))
    }
}
