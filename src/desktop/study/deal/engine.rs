//! The deck shares the card-report worker. Only the latest selection owns its reply.
use super::{Picker, Setup, explorer::State};
use crate::desktop::{limits::Panel, model::Limits};
use eframe::egui::Context;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::JoinHandle,
};
use wsolver::postflop::Preflight;

const SKEW: &str = "combined weight skew exceeds 1e24 across the two ranges";

pub(super) enum Check {
    Queued(Setup),
    Running(State<Setup>),
}

impl Picker {
    pub(super) fn poll_river(
        &mut self,
        ctx: &Context,
        worker: &mut Option<JoinHandle<()>>,
        limits: &mut Panel,
        previous: u32,
    ) {
        // A cancelled report or earlier card must release the slot first.
        let mut state = match self.check.take() {
            Some(Check::Queued(child)) if worker.is_none() => {
                State::start(ctx, worker, limits, move |cancel, _| admit(child, cancel))
            }
            Some(Check::Running(state)) => state,
            other => {
                self.check = other;
                return;
            }
        };
        state.poll();
        match state {
            State::Running(_) => self.check = Some(Check::Running(state)),
            State::Failed(error) => self.note.push_str(&format!("\n{error}")),
            State::Ready(child) => {
                if child.limits.compact.is_none() {
                    let cap = child.limits.max_memory_mb;
                    let budget = if cap < previous {
                        format!("Memory limit drops from {previous} to {cap} MiB.")
                    } else {
                        format!("Memory limit stays at {cap} MiB.")
                    };
                    self.note.push_str(&format!(
                        "\nHand weights vary too much for Compact. Fresh Native solve · {budget}"
                    ));
                }
                self.child = Some(child);
            }
        }
    }
}

// Called only for a Compact river. A failed estimate never starts a solve.
fn admit(mut child: Setup, cancel: &AtomicBool) -> Result<Setup, String> {
    let tree = child.study_tree()?;
    match Preflight::new(tree.spot().clone(), child.limits.sharing(), cancel) {
        Ok(_) => return Ok(child),
        Err(error) if error == SKEW && !cancel.load(Ordering::Relaxed) => {}
        Err(error) => return Err(error),
    }
    child.limits.compact = None;
    child.limits.max_memory_mb = child.limits.max_memory_mb.min(Limits::STANDARD_MIB);
    let tree = child.study_tree()?;
    let estimate = wsolver::estimate(tree.spot().clone())?;
    if !estimate.fits {
        return Err(format!(
            "These weights are too uneven for Compact. Native exceeds the {} MiB or tree limit. Try another card or line.",
            child.limits.max_memory_mb
        ));
    }
    Ok(child)
}
