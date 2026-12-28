//! A single worker owns the trainer through pauses and published results.
use crate::desktop::model::{Setup, Study};
use std::{
    ops::ControlFlow,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use wsolver::{
    navigation::{CompactStep, Solved},
    postflop::Progress,
};

struct Request {
    cap: u32,
    goal: f32,
    line: Vec<String>,
    previous: Weak<Solved>,
}

#[derive(Default)]
struct Signals {
    cancel: AtomicBool,
    pause: AtomicBool,
    // Replace one sample instead of queuing repaints or every measured round.
    latest: Mutex<Option<Progress>>,
}

pub(super) struct Worker {
    send: SyncSender<Request>,
    replies: Receiver<Result<Boundary, String>>,
    signals: Arc<Signals>,
    pub handle: Option<JoinHandle<()>>,
}

pub(super) struct Boundary {
    pub study: Option<Study>,
    pub active: f64,
    pub bytes: usize,
    pub closed: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.signals.cancel.store(true, Relaxed);
        // Dropping the command sender also wakes an idle trainer.
    }
}

impl Worker {
    pub fn start(setup: Setup, drain: impl FnOnce() + Send + 'static) -> Result<Self, String> {
        let (send, commands) = mpsc::sync_channel::<Request>(1);
        let (results, replies) = mpsc::sync_channel(1);
        let signals = Arc::<Signals>::default();
        let control = signals.clone();
        let handle = thread::Builder::new()
            .spawn(move || {
                drain();
                let mut trainer = None;
                while let Ok(request) = commands.recv() {
                    // Saving or a dismissed analysis may briefly retain the old
                    // navigator after Study and its derived rows have been dropped.
                    while request.previous.strong_count() != 0 {
                        if control.cancel.load(Relaxed) {
                            return;
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                    if control.cancel.load(Relaxed) {
                        return;
                    }
                    let step: Result<Boundary, String> = (|| {
                        if trainer.is_none() {
                            trainer = Some(setup.live_session(&control.cancel)?);
                        }
                        let live = trainer.as_mut().unwrap();
                        let step =
                            live.advance(request.cap, request.goal, &control.cancel, |p| {
                                *control.latest.lock().unwrap() = Some(p);
                                if control.pause.load(Relaxed) {
                                    ControlFlow::Break(())
                                } else {
                                    ControlFlow::Continue(())
                                }
                            })?;
                        let study = match step {
                            CompactStep::Paused(_) => None,
                            CompactStep::Solved(s) => Some(Study::from_live(*s, &request.line)?),
                        };
                        Ok(Boundary {
                            study,
                            active: live.active_seconds(),
                            bytes: live.estimated_bytes(),
                            closed: live.is_closed(),
                        })
                    })();
                    let finished = !step.as_ref().is_ok_and(|b| !b.closed);
                    if results.send(step).is_err() || finished {
                        return;
                    }
                }
            })
            .map_err(|e| format!("Could not start live analysis. {e}"))?;
        Ok(Self {
            send,
            replies,
            signals,
            handle: Some(handle),
        })
    }

    pub fn advance(&self, setup: &Setup, previous: Weak<Solved>) -> Result<(), String> {
        self.signals.pause.store(false, Relaxed);
        self.send
            .try_send(Request {
                cap: setup.limits.max_iterations,
                goal: setup.goal()?,
                line: setup.line.clone(),
                previous,
            })
            .map_err(|_| "Live analysis is no longer available. Start a new solve.".into())
    }

    pub fn pause(&self) {
        self.signals.pause.store(true, Relaxed);
    }

    pub fn progress(&self) -> Option<Progress> {
        *self.signals.latest.lock().unwrap()
    }

    pub fn poll(&self) -> Option<Result<Boundary, String>> {
        match self.replies.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("Live analysis stopped unexpectedly.".into()))
            }
        }
    }
}
