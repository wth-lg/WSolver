//! The card owns one reviewed generation. Only a confirmed switch releases Study.
mod card;

use super::{
    worker::{Boundary, Read, Trainer},
    *,
};
use crate::desktop::{
    model::{Compact, LINE_UNAVAILABLE, chips},
    store,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    thread::{self, JoinHandle},
};
use wsolver::{
    navigation::{
        CompactStep, Method,
        local::{self, Entry},
    },
    postflop::Progress,
};

pub(super) const ELIGIBILITY: &str =
    "Save progress works with live Stock at round 1 or a multiple of 10, before time runs out.";

fn directory() -> Result<PathBuf, String> {
    Ok(store::directory()?.join("Live Stock"))
}

struct Review {
    entry: Entry,
    original: Result<Setup, String>,
}

fn original(entry: &Entry) -> Result<Setup, String> {
    let info = entry.info()?;
    let setup: Setup = serde_json::from_slice(&info.recipe)
        .map_err(|_| "This save has an unreadable Study setup.")?;
    setup
        .study_tree()?
        .decision(&setup.line)
        .map_err(|_| LINE_UNAVAILABLE)?;
    if setup.limits.compact != Some(Compact::Stock)
        || setup.limits.sharing() != info.requested
        || setup.limits.max_memory_mb as usize != info.max_memory_mb
        || info.active_seconds >= f64::from(setup.limits.max_seconds)
        || info.cap < setup.limits.max_iterations
        || info.target <= 0.
        || info.target > setup.goal()?
    {
        return Err("The saved progress does not match its original Stock settings.".into());
    }
    Ok(setup)
}

pub(super) struct Reload {
    entry: Entry,
    readers: Vec<Weak<Solved>>,
}

pub(super) fn restore(
    setup: &Setup,
    saved: Reload,
    cancel: &AtomicBool,
) -> Result<(Trainer, Progress, Boundary), String> {
    while saved.readers.iter().any(|r| r.strong_count() > 0) {
        if cancel.load(Ordering::Relaxed) {
            return Err("Reopening cancelled.".into());
        }
        thread::sleep(Duration::from_millis(10));
    }
    let tree = setup.study_tree()?;
    tree.decision(&setup.line).map_err(|_| LINE_UNAVAILABLE)?;
    let (live, step) = local::restore(&directory()?, &saved.entry, tree, cancel)?;
    let progress = match &step {
        CompactStep::Paused(p) => *p,
        CompactStep::Solved(s) => match s.method() {
            Method::Compact(info) => info.progress,
            Method::Native => return Err("Expected a Compact result.".into()),
        },
    };
    let trainer = Trainer {
        live,
        recipe: saved.entry.info()?.recipe.clone(),
    };
    let boundary = trainer.report(step, &setup.line)?;
    Ok((trainer, progress, boundary))
}

pub(in crate::desktop) struct Panel {
    saving: bool,
    state: StateOfFile,
}

enum StateOfFile {
    Checking(JoinHandle<Result<Option<Review>, String>>),
    Ready(Option<Box<Review>>),
    ConfirmDelete(Box<Review>),
    Deleting(JoinHandle<Result<(), String>>),
    Saving(Read<Result<(), String>>),
    Notice(Result<&'static str, String>),
}

enum Choice {
    Back,
    Remove,
    Load,
    Save,
}

use StateOfFile::*;

impl Panel {
    pub(in crate::desktop) fn open(saving: bool, blocked: bool) -> Self {
        let state = if blocked {
            Notice(Err(
                "Wait for the current job to finish before opening saved progress.".into(),
            ))
        } else {
            match thread::Builder::new().spawn(|| {
                Ok(local::preview(&directory()?)?.map(|entry| Review {
                    original: original(&entry),
                    entry,
                }))
            }) {
                Ok(job) => Checking(job),
                Err(e) => Notice(Err(format!("Could not check for saved progress. {e}"))),
            }
        };
        Self { saving, state }
    }

    fn poll(&mut self, ctx: &Context) {
        match &self.state {
            Saving(job) => {
                if let Some(answer) = job.poll() {
                    self.state = Notice(answer.map_err(String::from).and_then(|r| r)
                        .map(|_| "Progress saved. Reopen it from Study → Solve settings → Saved progress."));
                    return;
                }
            }
            Checking(job) if !job.is_finished() => (),
            Deleting(job) if !job.is_finished() => (),
            Checking(_) | Deleting(_) => {
                let failure = "The saved progress worker stopped unexpectedly.";
                self.state = match std::mem::replace(&mut self.state, Ready(None)) {
                    Checking(job) => match job.join().unwrap_or_else(|_| Err(failure.into())) {
                        Ok(review) => Ready(review.map(Box::new)),
                        Err(e) => Notice(Err(e)),
                    },
                    Deleting(job) => Notice(
                        job.join()
                            .unwrap_or_else(|_| Err(failure.into()))
                            .map(|_| "Saved progress deleted. Your open Study is unchanged."),
                    ),
                    _ => unreachable!(),
                };
                return;
            }
            _ => return,
        }
        ctx.request_repaint_after(Duration::from_millis(40));
    }
}

impl Desk {
    pub(super) fn progress_view(&mut self, ui: &mut Ui) {
        let mut panel = self.progress.take().unwrap();
        panel.poll(ui.ctx());
        let incoming = panel
            .saving
            .then(|| self.live.as_ref()?.worker.progress())
            .flatten();
        let Some(choice) = panel.draw(ui, &self.setup, incoming) else {
            self.progress = Some(panel);
            return;
        };
        ui.ctx().request_repaint();
        panel.state = match (choice, panel.state) {
            (Choice::Back, ConfirmDelete(review)) => Ready(Some(review)),
            (Choice::Back, Saving(job)) => {
                job.cancel();
                Saving(job)
            }
            (Choice::Remove, Ready(Some(review))) => ConfirmDelete(review),
            (Choice::Remove, ConfirmDelete(review)) => {
                match thread::Builder::new()
                    .spawn(move || local::remove(&directory()?, &review.entry))
                {
                    Ok(job) => Deleting(job),
                    Err(e) => Notice(Err(format!("Could not delete saved progress. {e}"))),
                }
            }
            (Choice::Save, Ready(review)) => {
                let job = self.live.as_mut().and_then(|live| {
                    live.worker.request(move |trainer, cancel| {
                        Ok(directory().and_then(|dir| {
                            local::save(
                                &dir,
                                review.as_ref().map(|r| &r.entry),
                                &trainer.recipe,
                                &trainer.live,
                                cancel,
                            )
                        }))
                    })
                });
                match job {
                    Some(job) => Saving(job),
                    None => Notice(Err(
                        "An inspection is finishing. Go back and try again.".into()
                    )),
                }
            }
            (Choice::Load, Ready(Some(review))) => {
                if let Err(e) = self.reopen_progress(*review) {
                    Notice(Err(e))
                } else {
                    return;
                }
            }
            _ => return,
        };
        self.progress = Some(panel);
    }

    fn reopen_progress(&mut self, review: Review) -> Result<(), String> {
        let original = review.original?;
        let info = review.entry.info()?;
        let mut draft = original.clone();
        draft.limits.max_iterations = info.cap;
        draft.target = chips(info.target);
        draft.check_size()?;
        let mut readers: Vec<_> = self
            .parents
            .iter()
            .map(|(_, s)| Arc::downgrade(&s.study.solved))
            .collect();
        if let State::Ready(s) = &self.state {
            readers.push(Arc::downgrade(&s.study.solved));
        }
        self.release_live();
        self.parents.clear();
        self.state = State::Editing;
        let reload = Reload {
            entry: review.entry,
            readers,
        };
        self.live = Some(Analysis {
            worker: Worker::spawn(original, self.drain(), Some(reload))?,
            phase: Phase::Restoring(Box::new(draft)),
            active: 0.,
            bytes: 0,
            can_save: false,
        });
        Ok(())
    }
}

pub(super) use card::loading;
