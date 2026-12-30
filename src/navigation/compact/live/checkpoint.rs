use super::{CompactSession, CompactStep, Mode, Session, Tree};
use crate::{
    Spot,
    postflop::{CheckpointScope, Measurement},
};
use std::{
    io::{Read, Write},
    sync::atomic::{AtomicBool, Ordering},
};

impl CompactSession {
    /// Check save eligibility without I/O or copying rows. Returns the
    /// original [Tree::spot] and current measurement, including the requested
    /// sharing mode, absolute round, target and cap. The tree expands lines
    /// at construction and keeps the original limits across advances.
    /// Keep this spot for restore. A result can have updated limits and the
    /// trainer can rescale ranges. [Self::active_seconds] includes setup.
    pub fn checkpoint_info(&self) -> Result<(&Spot, Measurement<'_>), String> {
        Ok((self.tree.spot(), self.session.navigation_checkpoint()?))
    }

    /// Stream an open, unlocked Compact session at round one or a multiple of
    /// ten. The stream omits the prior scheduled report needed if extending
    /// another cap runs out of time.
    /// The stream keeps the method, original HS horizon and any forecast.
    /// Keep the original spot and requested mode from [Self::checkpoint_info]
    /// with the stream. Use trusted private storage and discard failed writes.
    /// See [Session::write_checkpoint] for format and cancellation limits.
    pub fn write_checkpoint(&self, writer: impl Write, cancel: &AtomicBool) -> Result<(), String> {
        self.write_scoped(writer, CheckpointScope::Build, cancel)
    }

    pub(in crate::navigation::compact) fn write_scoped(
        &self,
        writer: impl Write,
        scope: CheckpointScope,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.checkpoint_info()?;
        self.session.write_for(writer, scope, cancel)
    }
}

impl Tree {
    /// Reopen [CompactSession::write_checkpoint] on the same build using the
    /// original tree and requested mode. The new session has a fresh revision
    /// owner. The returned step reproduces the pause or stop without training.
    /// Pass a reader ending exactly at the checkpoint. Run on a worker.
    /// Reading and remeasurement consume active time. The memory budget
    /// includes one independent result, even for a pause.
    ///
    /// ```
    /// use std::ops::ControlFlow::{Break, Continue};
    /// use wsolver::{navigation::{Tree, CompactStep}, postflop::{sharing::Mode, update::Schedule}};
    /// let cancel = &false.into();
    /// let tree = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?;
    /// let mut live = tree.compact_session(Schedule::Stock, Mode::Suits, cancel)?;
    /// live.advance(80, 0., cancel, |_| Break(()))?;
    /// let (spot, measured) = live.checkpoint_info()?;
    /// let (recipe, mode) = (spot.clone(), measured.requested);
    /// let mut bytes = Vec::new(); // Small example. Stream large states directly.
    /// live.write_checkpoint(&mut bytes, cancel)?;
    /// drop(live);
    /// let (mut live, step) = Tree::new(recipe)?.restore_compact_session(&bytes[..], mode, cancel)?;
    /// assert!(matches!(step, CompactStep::Paused(p) if p.iterations == 1));
    /// let result = live.advance(80, 0., cancel, |_| Continue(()))?;
    /// assert!(matches!(result, CompactStep::Solved(s) if s.solution().iterations == 80));
    /// # Ok::<(), String>(())
    /// ```
    pub fn restore_compact_session(
        self,
        reader: impl Read,
        requested: Mode,
        cancel: &AtomicBool,
    ) -> Result<(CompactSession, CompactStep), String> {
        self.restore_scoped(reader, requested, CheckpointScope::Build, cancel)
    }

    pub(in crate::navigation::compact) fn restore_scoped(
        self,
        reader: impl Read,
        requested: Mode,
        scope: CheckpointScope,
        cancel: &AtomicBool,
    ) -> Result<(CompactSession, CompactStep), String> {
        self.check_compact_input()?;
        let session = Session::read_navigation_checkpoint(
            scope,
            self.spot.clone(),
            requested,
            reader,
            cancel,
        )?;
        let mut live = self.attach(session)?;
        let (stop, progress, nodes) = live.session.navigation_report()?;
        live.regular = Some(progress);
        let step = live.publish(stop, progress, nodes, cancel)?;
        if cancel.load(Ordering::Relaxed) {
            return Err("postflop training cancelled".into());
        }
        Ok((live, step))
    }
}
