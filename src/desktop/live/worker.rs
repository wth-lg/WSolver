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
    navigation::{CompactSession, CompactStep, Solved},
    postflop::{Progress, inspect::Revision},
};

enum Command {
    Advance(Request),
    Read(Box<dyn FnOnce(&Trainer) + Send>),
}

// Each read owns its reply channel. Dropping the receiver invalidates
// exactly that request, even if the worker has already sent its answer.
pub(super) struct Read<T, E = &'static str> {
    reply: Receiver<Result<T, E>>,
    cancel: Weak<AtomicBool>,
}

impl<T, E> Drop for Read<T, E> {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl<T, E> Read<T, E> {
    pub fn cancel(&self) {
        if let Some(cancel) = self.cancel.upgrade() {
            cancel.store(true, Relaxed);
        }
    }

    pub fn poll(&self) -> Option<Result<T, E>>
    where
        E: From<&'static str>,
    {
        match self.reply.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Live analysis is unavailable.".into())),
        }
    }
}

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
    send: SyncSender<Command>,
    reading: Weak<AtomicBool>,
    replies: Receiver<Result<Boundary, String>>,
    signals: Arc<Signals>,
    pub handle: Option<JoinHandle<()>>,
}

pub(super) struct Trainer {
    pub live: CompactSession,
    #[cfg(target_os = "macos")]
    pub recipe: Vec<u8>,
}

pub(super) struct Boundary {
    #[cfg(target_os = "macos")]
    pub can_save: bool,
    pub study: Option<Study>,
    pub active: f64,
    pub bytes: usize,
    pub revision: Option<Revision>,
}

impl Trainer {
    fn new(setup: &Setup, cancel: &AtomicBool) -> Result<Self, String> {
        let live = setup.live_session(cancel)?;
        #[cfg(target_os = "macos")]
        let recipe = if setup.limits.compact == Some(crate::desktop::model::Compact::Stock) {
            serde_json::to_vec(setup).map_err(|_| "Could not retain the live setup.")?
        } else {
            Vec::new()
        };
        Ok(Self {
            live,
            #[cfg(target_os = "macos")]
            recipe,
        })
    }

    pub fn report(&self, step: CompactStep, line: &[String]) -> Result<Boundary, String> {
        let study = match step {
            CompactStep::Paused(_) => None,
            CompactStep::Solved(s) => Some(Study::from_live(*s, line)?),
        };
        Ok(Boundary {
            study,
            active: self.live.active_seconds(),
            bytes: self.live.estimated_bytes(),
            revision: self.live.revision(),
            #[cfg(target_os = "macos")]
            can_save: !self.recipe.is_empty() && self.live.checkpoint_info().is_ok(),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.signals.cancel.store(true, Relaxed);
        // Dropping the command sender also wakes an idle trainer.
    }
}

impl Worker {
    pub fn start(setup: Setup, drain: impl FnOnce() + Send + 'static) -> Result<Self, String> {
        Self::spawn(
            setup,
            drain,
            #[cfg(target_os = "macos")]
            None,
        )
    }

    pub fn spawn(
        setup: Setup,
        drain: impl FnOnce() + Send + 'static,
        #[cfg(target_os = "macos")] saved: Option<super::progress::Reload>,
    ) -> Result<Self, String> {
        // One outstanding read and a reserved slot for Advance if the user
        // closes the inspector while a cancelled read is still draining.
        let (send, commands) = mpsc::sync_channel::<Command>(2);
        let (results, replies) = mpsc::sync_channel(1);
        let signals = Arc::<Signals>::default();
        let control = signals.clone();
        let handle = thread::Builder::new()
            .spawn(move || {
                drain();
                if control.cancel.load(Relaxed) {
                    return;
                }
                let mut trainer = None;
                #[cfg(target_os = "macos")]
                if let Some(entry) = saved {
                    match super::progress::restore(&setup, entry, &control.cancel) {
                        Ok((restored, sample, boundary)) => {
                            *control.latest.lock().unwrap() = Some(sample);
                            if results.send(Ok(boundary)).is_err() {
                                return;
                            }
                            trainer = Some(restored);
                        }
                        Err(error) => {
                            let _ = results.send(Err(error));
                            return;
                        }
                    }
                }
                while let Ok(command) = commands.recv() {
                    let request = match command {
                        Command::Read(read) => {
                            if let Some(trainer) = &trainer {
                                read(trainer);
                            }
                            continue;
                        }
                        Command::Advance(request) => request,
                    };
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
                            trainer = Some(Trainer::new(&setup, &control.cancel)?);
                        }
                        let trainer = trainer.as_mut().unwrap();
                        let step = trainer.live.advance(
                            request.cap,
                            request.goal,
                            &control.cancel,
                            |p| {
                                *control.latest.lock().unwrap() = Some(p);
                                if control.pause.load(Relaxed) {
                                    ControlFlow::Break(())
                                } else {
                                    ControlFlow::Continue(())
                                }
                            },
                        )?;
                        trainer.report(step, &request.line)
                    })();
                    let finished = !step.as_ref().is_ok_and(|b| b.revision.is_some());
                    if results.send(step).is_err() || finished {
                        return;
                    }
                }
            })
            .map_err(|e| format!("Could not start live analysis. {e}"))?;
        Ok(Self {
            send,
            reading: Weak::new(),
            replies,
            signals,
            handle: Some(handle),
        })
    }

    pub fn advance(&self, setup: &Setup, previous: Weak<Solved>) -> Result<(), String> {
        self.signals.pause.store(false, Relaxed);
        self.send
            .try_send(Command::Advance(Request {
                cap: setup.limits.max_iterations,
                goal: setup.goal()?,
                line: setup.line.clone(),
                previous,
            }))
            .map_err(|_| "Live analysis is no longer available. Start a new solve.".into())
    }

    // None means the preceding read has yet to release its scratch.
    pub fn read<T: Send + 'static>(
        &mut self,
        run: impl FnOnce(&CompactSession, &AtomicBool) -> Result<T, &'static str> + Send + 'static,
    ) -> Option<Read<T>> {
        self.request(move |trainer, cancel| run(&trainer.live, cancel))
    }

    pub fn request<T: Send + 'static, E: From<&'static str> + Send + 'static>(
        &mut self,
        run: impl FnOnce(&Trainer, &AtomicBool) -> Result<T, E> + Send + 'static,
    ) -> Option<Read<T, E>> {
        if self.reading.strong_count() != 0 {
            return None;
        }
        let (send, reply) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        self.reading = Arc::downgrade(&cancel);
        // On disconnect the read's receiver reports the failure.
        let _ = self.send.try_send(Command::Read(Box::new(move |live| {
            let answer = if cancel.load(Relaxed) {
                Err("Request cancelled.".into())
            } else {
                run(live, &cancel)
            };
            let _ = send.send(answer);
        })));
        Some(Read {
            reply,
            cancel: self.reading.clone(),
        })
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
