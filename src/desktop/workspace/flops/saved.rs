//! The picker owns one worker. Only a fully restored report replaces the browser.
use super::{Data, compare, example};
use crate::desktop::{
    paint::*,
    store::{
        self,
        reports::{self, Entry, Header, INVALID},
    },
};
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};
use wsolver::reports::flops::strategy::archive;

pub(super) enum Done {
    Close,
    Compared(Box<compare::Changes>),
    Saved(String),
    Opened(Box<(Data, Vec<usize>, compare::View)>),
}

enum Reply {
    Finish(Done),
    List(Vec<Entry>),
    Removed,
}

fn reopen(entry: Entry, cancel: &AtomicBool) -> Result<Reply, String> {
    let (mut header, bytes) = reports::open(&entry)?;
    let line = std::mem::take(&mut header.setup.line);
    let mut data = Data::load(Some(header.setup), cancel).map_err(|_| INVALID)?;
    data.copied = data.setup != example();
    let index = data.tree.decision(&line).map_err(|_| INVALID)?.index;
    let set = archive::restore(
        data.tree.spot(),
        &header.boards,
        data.engine(),
        &bytes,
        cancel,
    )
    .map_err(|_| INVALID)?;
    let selected = header
        .boards
        .iter()
        .map(|cards| {
            data.catalog
                .boards
                .iter()
                .position(|b| b.cards == *cards)
                .ok_or(INVALID)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let comparison = archive::Comparison {
        set,
        cache: Ok(bytes),
    };
    let view = compare::View::reopen(
        &data.tree,
        index,
        comparison,
        entry,
        header.by,
        header.focus,
    )?;
    Ok(Reply::Finish(Done::Opened(Box::new((
        data, selected, view,
    )))))
}

struct Job {
    label: &'static str,
    cancel: Option<Arc<AtomicBool>>,
    rx: Receiver<Result<Reply, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(stop) = &self.cancel {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

struct Draft {
    header: Header,
    cache: Result<Arc<Vec<u8>>, String>,
    measured: usize,
    focus: bool,
}

#[derive(Default)]
pub(super) struct Dialog {
    draft: Option<Box<Draft>>,
    base: Option<(Entry, Vec<String>)>,
    items: Vec<Entry>,
    confirm: Option<usize>,
    job: Option<Job>,
    error: Option<String>,
}

impl Dialog {
    pub fn save(header: Header, cache: Result<Arc<Vec<u8>>, String>, measured: usize) -> Self {
        Self {
            draft: Some(Box::new(Draft {
                header,
                cache,
                measured,
                focus: true,
            })),
            ..Self::default()
        }
    }

    pub fn list(ctx: &Context) -> Self {
        let mut dialog = Self::default();
        dialog.refresh(ctx);
        dialog
    }

    pub fn compare(ctx: &Context, entry: Entry, line: Vec<String>) -> Self {
        Self {
            base: Some((entry, line)),
            ..Self::list(ctx)
        }
    }

    fn refresh(&mut self, ctx: &Context) {
        self.start(ctx, "Reading saved reports…", true, |stop| {
            reports::list(stop).map(Reply::List)
        });
    }

    fn start(
        &mut self,
        ctx: &Context,
        label: &'static str,
        read_only: bool,
        task: impl FnOnce(&AtomicBool) -> Result<Reply, String> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = read_only.then(|| stop.clone());
        let wake = ctx.clone();
        self.error = None;
        if thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(task(&stop));
                wake.request_repaint();
            })
            .is_err()
        {
            self.error = Some("Could not start the report worker. Try again.".into());
        } else {
            self.job = Some(Job { label, cancel, rx });
        }
        ctx.request_discard("Start report worker");
    }

    fn poll(&mut self, ctx: &Context) -> Option<Done> {
        let job = self.job.as_ref()?;
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Disconnected) => Err("Report worker stopped. Try again.".into()),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return None;
            }
        };
        self.job = None;
        match result {
            Ok(Reply::Finish(done)) => return Some(done),
            Ok(Reply::List(items)) => self.items = items,
            Ok(Reply::Removed) => {
                if let Some(i) = self.confirm.take() {
                    self.items.remove(i);
                }
            }
            Err(e) => {
                self.error = Some(e);
                self.confirm = None;
                if let Some(draft) = &mut self.draft {
                    draft.focus = true;
                }
            }
        }
        ctx.request_discard("Update report dialog");
        None
    }

    pub fn show(&mut self, ctx: &Context) -> Option<Done> {
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escape && self.job.as_ref().is_some_and(|j| j.cancel.is_some()) {
            return Some(Done::Close);
        }
        if let Some(done) = self.poll(ctx) {
            return Some(done);
        }
        let frame = Frame::new().inner_margin(24).corner_radius(16).fill(PANEL);
        let modal = Modal::new(Id::unique("local flop comparisons"))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(512.);
                ui.spacing_mut().item_spacing = vec2(10., 12.);
                if let Some(job) = &self.job {
                    ui.heading(job.label);
                    return job.cancel.is_some() && ui.button("Cancel").clicked();
                }
                if let Some(i) = self.confirm {
                    return self.confirm_remove(ui, i);
                }
                let close = if self.draft.is_some() {
                    self.name_report(ui)
                } else {
                    self.picker(ui)
                };
                if let Some(e) = &self.error {
                    ui.colored_label(GOLD, e);
                }
                close
            });
        if modal.inner || ((escape || modal.should_close()) && self.job.is_none()) {
            if self.confirm.take().is_none() {
                return Some(Done::Close);
            }
            ctx.request_discard("Keep report");
        }
        None
    }

    fn confirm_remove(&mut self, ui: &mut Ui, i: usize) -> bool {
        ui.heading("Remove saved report?");
        let entry = self.items[i].clone();
        ui.label(
            RichText::new(entry.name.as_deref().unwrap_or("Damaged report"))
                .color(MINT)
                .size(18.),
        );
        ui.label("This deletes the report and its drills from this Mac. You can’t undo it.");
        let (cancel, remove) = actions(ui, "Remove report", CORAL);
        if remove {
            self.start(ui.ctx(), "Removing report…", false, move |_| {
                reports::remove(&entry)?;
                Ok(Reply::Removed)
            });
        }
        cancel
    }

    fn name_report(&mut self, ui: &mut Ui) -> bool {
        let Some(draft) = &mut self.draft else {
            return false;
        };
        let cache = match &draft.cache {
            Err(reason) => {
                ui.heading("Report unavailable to save");
                ui.colored_label(GOLD, reason);
                ui.label("You can still use this comparison and its available drills.");
                return ui.button("Back to report").clicked();
            }
            Ok(bytes) => bytes,
        };
        ui.heading("Save report on this Mac");
        let n = draft.header.boards.len();
        ui.label(format!(
            "Measured {} of {n} flops. Save all decisions and the current view.",
            draft.measured
        ));
        ui.label("Includes your ranges and results. Practice starts with fresh deals.");
        let id = ui.label("Report name").id;
        let name = &mut draft.header.name;
        let input = TextEdit::singleline(name)
            .font(FontId::proportional(17.))
            .hint_text("Up to 24 characters")
            .char_limit(reports::NAME_LIMIT + 1);
        let field = ui.add_sized([512., 36.], input).labelled_by(id);
        if draft.focus {
            field.request_focus();
            draft.focus = false;
        }
        if field.changed() {
            self.error = None;
        }
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let (cancel, save) = actions(ui, "Save report", MINT);
        if save || enter {
            if !store::valid_name(name) || name.chars().count() > reports::NAME_LIMIT {
                self.error = Some("Use 1–24 characters without leading or trailing spaces.".into());
                field.request_focus();
            } else {
                let header = draft.header.clone();
                let cache = cache.clone();
                self.start(ui.ctx(), "Saving report…", false, move |_| {
                    reports::save(&header, &cache)?;
                    Ok(Reply::Finish(Done::Saved(header.name)))
                });
            }
        }
        cancel
    }

    fn picker(&mut self, ui: &mut Ui) -> bool {
        let comparing = self.base.is_some();
        if let Some((a, _)) = &self.base {
            ui.heading("Compare saved report");
            ui.label(
                RichText::new(format!("A  ·  {}", a.name.as_deref().unwrap_or_default()))
                    .color(MINT),
            );
            ui.label("Choose B for this decision. Ranges and flops may differ. Pot, stacks and betting rules through the river must match.");
        } else {
            ui.heading("Saved reports");
            ui.label(format!(
                "{} of {} on this Mac  ·  Reopen without solving or changing Study.",
                self.items.len(),
                reports::CAPACITY
            ));
            if self.items.is_empty() && self.error.is_none() {
                ui.label(
                    "Run a comparison, then choose Save report… to keep its decisions and drills.",
                );
            }
        }
        let mut open = None;
        let mut others = false;
        for (i, entry) in self.items.iter().enumerate() {
            if self
                .base
                .as_ref()
                .is_some_and(|(a, _)| a.name == entry.name)
            {
                continue;
            }
            others = true;
            let name = entry.name.as_deref().unwrap_or("Damaged report");
            ui.push_id((i, name), |ui| {
                ui.horizontal(|ui| {
                    let title = Label::new(RichText::new(name).size(16.).color(TEXT)).truncate();
                    ui.add_sized([if comparing { 325. } else { 225. }, 32.], title)
                        .on_hover_text(name);
                    let count = match entry.count {
                        0 => String::new(),
                        1 => "1 flop".into(),
                        n => format!("{n} flops"),
                    };
                    ui.add_sized([64., 32.], Label::new(count));
                    if entry.name.is_none() {
                        ui.allocate_space(vec2(90., 32.));
                    } else if row_button(
                        ui,
                        if comparing { "Compare" } else { "Reopen" },
                        name,
                        Some(MINT),
                    ) {
                        open = Some(entry.clone());
                    }
                    if !comparing && row_button(ui, "Remove…", name, None) {
                        self.confirm = Some(i);
                        self.error = None;
                        ui.ctx().request_discard("Confirm removing report");
                    }
                })
            });
        }
        if comparing && !others && self.error.is_none() {
            ui.label("Save another flop report to compare it here.");
        }
        if let Some(entry) = open {
            if let Some((a, line)) = self.base.clone() {
                self.start(ui.ctx(), "Comparing saved decisions…", true, move |stop| {
                    let changes = compare::Changes::open([a, entry], &line, stop)?;
                    Ok(Reply::Finish(Done::Compared(Box::new(changes))))
                });
            } else {
                self.start(ui.ctx(), "Reading saved report…", true, move |stop| {
                    reopen(entry, stop)
                });
            }
        }
        ui.horizontal(|ui| {
            let done = ui.add_sized([110., 36.], Button::new("Back")).clicked();
            if ui.add_sized([110., 36.], Button::new("Refresh")).clicked() {
                self.refresh(ui.ctx());
            }
            done
        })
        .inner
    }
}

fn row_button(ui: &mut Ui, label: &str, name: &str, accent: Option<Color32>) -> bool {
    let (_, rect) = ui.allocate_space(vec2(90., 32.));
    let response = button_response(ui, rect, label, accent);
    response.widget_info(|| {
        WidgetInfo::labeled(Role::Button, response.enabled(), format!("{label} {name}"))
    });
    response.clicked()
}

fn actions(ui: &mut Ui, label: &str, color: Color32) -> (bool, bool) {
    ui.horizontal(|ui| {
        let cancel = ui.add_sized([110., 36.], Button::new("Cancel")).clicked();
        let action = Button::new(RichText::new(label).color(INK)).fill(color);
        (cancel, ui.add_sized([156., 36.], action).clicked())
    })
    .inner
}
