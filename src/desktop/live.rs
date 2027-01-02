//! The active screen has no Study to save or grade. A published result owns
//! the refinement controls only while its exact navigator is still in Study.
mod inspect;
#[cfg(target_os = "macos")]
pub(super) mod progress;
mod view;
mod worker;

use super::{Desk, Session, State, model::Setup, paint::*};
use eframe::egui::*;
use std::{
    sync::{Arc, Weak},
    time::Duration,
};
use view::{Action, Draft};
use worker::Worker;
use wsolver::{navigation::Solved, postflop::inspect::Revision};

pub(super) struct Analysis {
    worker: Worker,
    phase: Phase,
    active: f64,
    bytes: usize,
    #[cfg(target_os = "macos")]
    can_save: bool,
}

enum Phase {
    Running,
    #[cfg(target_os = "macos")]
    Restoring(Box<Setup>),
    Pausing,
    Paused,
    Published(Weak<Solved>, Revision, Option<Tool>),
}

enum Tool {
    Refine(Draft),
    Inspect(Box<inspect::Inspector>),
}

impl Analysis {
    pub fn refine(&mut self, setup: &Setup) {
        if let Phase::Published(_, _, draft) = &mut self.phase {
            *draft = Some(Tool::Refine(Draft::new(
                setup,
                self.worker.progress().unwrap(),
            )));
        }
    }
}

impl Desk {
    pub(super) fn release_live(&mut self) {
        if let Some(mut live) = self.live.take() {
            self.retiring = live.worker.handle.take();
        }
    }

    pub(super) fn check_live_owner(&mut self) {
        if let Some(Analysis {
            phase: Phase::Published(owner, ..),
            ..
        }) = &self.live
            && !matches!(&self.state, State::Ready(s) if owner.ptr_eq(&Arc::downgrade(&s.study.solved)))
        {
            self.release_live();
        }
    }

    pub(super) fn start_live(&mut self, ctx: &Context) {
        let result = self
            .setup
            .check_size()
            .and_then(|_| self.setup.cards())
            .and_then(|_| self.setup.goal())
            .and_then(|_| Worker::start(self.setup.clone(), self.drain()));
        match result {
            Ok(worker) => {
                self.live = Some(Analysis {
                    worker,
                    phase: Phase::Running,
                    active: 0.,
                    bytes: 0,
                    #[cfg(target_os = "macos")]
                    can_save: false,
                });
                self.advance_live();
            }
            Err(e) => self.state = State::Failed(e.into()),
        }
        ctx.request_discard("Started live analysis");
    }

    fn advance_live(&mut self) {
        let previous = match &self.state {
            State::Ready(s) => Arc::downgrade(&s.study.solved),
            _ => Weak::new(),
        };
        // Drop the old navigator, derived decisions and drill before requesting
        // another set of rows. The worker waits for any outstanding readers.
        self.state = State::Editing;
        let live = self.live.as_mut().unwrap();
        live.phase = Phase::Running;
        if let Err(error) = live.worker.advance(&self.setup, previous) {
            self.release_live();
            self.state = State::Failed(error.into());
        }
    }

    pub(super) fn live_view(&mut self, ui: &mut Ui) -> bool {
        #[cfg(target_os = "macos")]
        if self.progress.is_some() {
            self.progress_view(ui);
            return true;
        }
        let Some(live) = &mut self.live else {
            return false;
        };
        if !matches!(live.phase, Phase::Published(..) | Phase::Paused) {
            match live.worker.poll() {
                None => ui.ctx().request_repaint_after(Duration::from_millis(50)),
                Some(Err(error)) => {
                    #[cfg(target_os = "macos")]
                    if matches!(live.phase, Phase::Restoring(_)) {
                        self.release_live();
                        self.limits.open(self.setup.limits);
                        self.progress = Some(progress::Panel::failed(error));
                        ui.ctx().request_discard("Reopen failed");
                        return true;
                    }
                    self.release_live();
                    self.state = State::Failed(error.into());
                    return false;
                }
                Some(Ok(done)) => {
                    #[cfg(target_os = "macos")]
                    {
                        if let Phase::Restoring(setup) = &live.phase {
                            self.setup.clone_from(setup);
                        }
                        live.can_save = done.can_save;
                    }
                    live.active = done.active;
                    live.bytes = done.bytes;
                    if let Some(study) = done.study {
                        let owner = Arc::downgrade(&study.solved);
                        self.state = State::Ready(Box::new(Session::new(study, None)));
                        if let Some(revision) = done.revision {
                            live.phase = Phase::Published(owner, revision, None);
                        } else {
                            self.release_live();
                        }
                        return false;
                    }
                    live.phase = Phase::Paused;
                }
            }
        }

        if matches!(live.phase, Phase::Published(_, _, None)) {
            return false;
        }
        match live.draw(ui, &self.setup) {
            None => return true,
            #[cfg(target_os = "macos")]
            Some(Action::Save) => self.progress = Some(progress::Panel::open(true, false)),
            Some(Action::Pause) => {
                live.worker.pause();
                live.phase = Phase::Pausing;
            }
            Some(Action::Resume) => self.advance_live(),
            Some(Action::Continue(goal, cap)) => {
                self.setup.target = super::model::chips(goal);
                self.setup.limits.max_iterations = cap;
                self.advance_live();
            }
            Some(Action::Inspect) => {
                if let Phase::Published(_, revision, tool) = &mut live.phase
                    && let State::Ready(session) = &self.state
                    && !session.practicing()
                {
                    *tool = Some(Tool::Inspect(Box::new(inspect::Inspector::new(
                        session,
                        revision.clone(),
                    ))));
                }
            }
            Some(Action::Back) => {
                if let Phase::Published(_, _, draft) = &mut live.phase {
                    *draft = None;
                }
            }
            Some(Action::Release) => {
                #[cfg(target_os = "macos")]
                if matches!(live.phase, Phase::Restoring(_)) {
                    self.limits.open(self.setup.limits);
                }
                self.release_live();
            }
        }
        ui.ctx().request_discard("Updated live analysis");
        true
    }
}
