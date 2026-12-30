//! The card owns one reviewed generation. Only a confirmed switch releases Study.
mod card;
mod record;
mod shelf;
use shelf::{Page, Request, Slot};

use super::{
    worker::{Boundary, Read, Trainer},
    *,
};
use crate::desktop::{
    model::{Compact, chips, schedule_name},
    store,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    thread::{self, JoinHandle},
};
use wsolver::{
    navigation::{
        CompactStep, Method, Tree,
        local::{self, Entry},
    },
    postflop::Progress,
};

pub(super) const ELIGIBILITY: &str = "Save at round 1 or a multiple of 10 before time runs out.";

struct Review {
    entry: Entry,
    original: Result<(String, Setup, Tree), String>,
}

fn saved_method(setup: &Setup, info: &local::Info) -> Result<&'static str, String> {
    if setup.limits.compact.map(Compact::schedule) != Some(info.method) {
        return Err("This save uses a different training method from its setup.".into());
    }
    if matches!(setup.limits.compact, Some(Compact::Hs15 | Compact::Hs30))
        && setup.limits.max_iterations != info.cap
    {
        return Err("This save changed the fixed round limit for its HS method.".into());
    }
    Ok(schedule_name(info.method))
}

fn original(entry: &Entry) -> Result<(String, Setup, Tree), String> {
    let info = entry.info()?;
    let (name, recipe) = record::decode(&info.recipe)?;
    let setup: Setup =
        serde_json::from_slice(recipe).map_err(|_| "This save has an unreadable Study setup.")?;
    saved_method(&setup, info)?;
    let tree = setup.study_tree()?;
    tree.decision(&setup.line)
        .map_err(|_| "The saved line does not belong to this Study setup.")?;
    if setup.limits.sharing() != info.requested
        || setup.limits.max_memory_mb as usize != info.max_memory_mb
        || info.active_seconds >= f64::from(setup.limits.max_seconds)
        || info.cap < setup.limits.max_iterations
        || info.target <= 0.
        || info.target > setup.goal()?
    {
        return Err("The saved progress does not match its original solver settings.".into());
    }
    Ok((name, setup, tree))
}

pub(super) struct Reload {
    slot: Slot,
    entry: Entry,
    tree: Tree,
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
    let (live, step) = local::restore(&saved.slot.directory()?, &saved.entry, saved.tree, cancel)?;
    let progress = match &step {
        CompactStep::Paused(p) => *p,
        CompactStep::Solved(s) => match s.method() {
            Method::Compact(info) => info.progress,
            Method::Native => return Err("Expected a Compact result.".into()),
        },
    };
    let trainer = Trainer {
        live,
        recipe: record::decode(&saved.entry.info()?.recipe)?.1.to_vec(),
    };
    let boundary = trainer.report(step, &setup.line)?;
    Ok((trainer, progress, boundary))
}

pub(in crate::desktop) struct Panel {
    saving: bool,
    slot: Slot,
    browsing: bool,
    name: String,
    state: StateOfFile,
}

enum StateOfFile {
    Checking(JoinHandle<Result<Page, String>>),
    Listing(Box<shelf::Shelf>),
    Ready(Option<Box<Review>>),
    ConfirmDelete(Box<Review>),
    ConfirmExample,
    Deleting(JoinHandle<Result<(), String>>),
    Saving(Read<(), String>),
    Notice(Result<&'static str, String>),
}

enum Choice {
    Back,
    Remove,
    Load,
    Example,
    Save(String),
    Pick(Slot),
    Browse,
}

use StateOfFile::*;

impl Panel {
    pub(in crate::desktop) fn open(saving: bool, blocked: bool) -> Self {
        let state = if blocked {
            Notice(Err(
                "Wait for the current job to finish before opening saved progress.".into(),
            ))
        } else {
            shelf::check(Request::Open, saving)
        };
        Self {
            saving,
            state,
            name: String::new(),
            slot: Slot::default(),
            browsing: false,
        }
    }

    pub(super) fn failed(error: String) -> Self {
        Self {
            saving: false,
            name: String::new(),
            slot: Slot::default(),
            browsing: false,
            state: Notice(Err(format!(
                "Couldn’t reopen progress.\n{error}\n\nYour previous setup is still editable. Choose Back to return to Solve settings."
            ))),
        }
    }

    fn poll(&mut self, ctx: &Context) {
        match &self.state {
            Saving(job) => {
                if let Some(answer) = job.poll() {
                    self.state = Notice(match answer {
                        Ok(()) => Ok(
                            "Progress saved on this Mac. After End live or a restart, choose Home → Saved progress.",
                        ),
                        Err(e) if e.contains("cancelled") => Ok(
                            "Save cancelled. Your live session and saved progress are unchanged.",
                        ),
                        Err(e) => Err(e),
                    });
                    return;
                }
            }
            Checking(job) if !job.is_finished() => (),
            Deleting(job) if !job.is_finished() => (),
            Checking(_) | Deleting(_) => {
                let failure = "The saved progress worker stopped unexpectedly.";
                self.state = match std::mem::replace(&mut self.state, Ready(None)) {
                    Checking(job) => match job.join().unwrap_or_else(|_| Err(failure.into())) {
                        Ok(Page::Study(slot, review)) => {
                            self.slot = slot;
                            Ready(review)
                        }
                        Ok(Page::List(shelf)) => {
                            self.browsing = true;
                            Listing(shelf)
                        }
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
        let slot = panel.slot;
        panel.state = match (choice, panel.state) {
            (Choice::Pick(slot), Listing(_)) => shelf::check(Request::Select(slot), panel.saving),
            (Choice::Browse, _) => {
                panel.name.clear();
                shelf::check(Request::All, panel.saving)
            }
            (Choice::Example, Ready(None)) if !panel.saving && !panel.browsing => ConfirmExample,
            (Choice::Back, ConfirmExample) => Ready(None),
            (Choice::Example, ConfirmExample) => {
                let mut setup = crate::desktop::library::CATCH.setup();
                setup.limits.compact = Some(Compact::Stock);
                setup.limits.max_iterations = 1;
                self.workspace.enter_live_study(&mut self.state);
                self.parents.clear();
                self.setup = setup;
                self.start_live(ui.ctx());
                return;
            }
            (Choice::Back, ConfirmDelete(review)) => Ready(Some(review)),
            (Choice::Back, Saving(job)) => {
                job.cancel();
                Saving(job)
            }
            (Choice::Remove, Ready(Some(review))) => ConfirmDelete(review),
            (Choice::Remove, ConfirmDelete(review)) => {
                match thread::Builder::new()
                    .spawn(move || local::remove(&slot.directory()?, &review.entry))
                {
                    Ok(job) => Deleting(job),
                    Err(e) => Notice(Err(format!("Could not delete saved progress. {e}"))),
                }
            }
            (Choice::Save(name), Ready(review)) => {
                let job = self.live.as_mut().and_then(|live| {
                    live.worker.request(move |trainer, cancel| {
                        local::save_study(
                            &slot.directory()?,
                            review.as_ref().map(|r| &r.entry),
                            &record::encode(name, &trainer.recipe)?,
                            &trainer.live,
                            cancel,
                        )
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
                if let Err(e) = self.reopen_progress(slot, *review) {
                    Notice(Err(e))
                } else {
                    return;
                }
            }
            _ => return,
        };
        self.progress = Some(panel);
    }

    fn reopen_progress(&mut self, slot: Slot, review: Review) -> Result<(), String> {
        let (_, original, tree) = review.original?;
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
        self.workspace.enter_live_study(&mut self.state);
        self.release_live();
        self.parents.clear();
        self.state = State::Editing;
        let reload = Reload {
            slot,
            entry: review.entry,
            tree,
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
