mod export;
mod review;
mod shared;
mod shortcut;
pub(in crate::desktop) use shortcut::Shortcut;

const REVIEW: &str = "Review file…";

use super::{
    Job, Setup, Study,
    files::{self, Entry, pin::Pin},
    filters::Filters,
};
use crate::desktop::{
    Session, limits, model::chips, paint::*, saved::row_label, workspace::SavedDrill,
};
use eframe::egui::*;

enum Update {
    List(Vec<Entry>, Pin),
    Pinned(Pin, usize),
    Review(Box<files::Prepared>),
    Exported,
    File(Box<files::portable::Document>),
    SharedDrill(Box<shared::Drill>),
    Study(Box<(Setup, Study)>),
    Drill(Box<SavedDrill>),
}

impl SavedDrill {
    fn load(entry: Entry) -> Result<Box<Self>, String> {
        let (_, study) = files::reopen(&entry)?;
        let source = entry.preview.expect("only listed solutions can open");
        Ok(Box::new(Self {
            session: Session::saved_drill(study)?,
            slot: entry.slot,
            revision: entry.revision,
            name: source.name,
            method: source.method,
            decision: source.decision,
            focus: None,
        }))
    }
}

#[derive(Default)]
pub(in crate::desktop) struct View {
    rows: Vec<Entry>,
    pin: Pin,
    filters: Filters,
    pending: Option<(&'static str, Job<Update>)>,
    error: Option<String>,
    confirm: Option<Entry>,
    replace: Option<Entry>,
    drill: Option<Box<SavedDrill>>,
    focus_slot: Option<(usize, &'static str)>,
    export: Option<export::Review>,
    review: Option<review::Review>,
    focus_review: bool,
    shared: Option<Box<shared::Drill>>,
    receipt: Option<String>,
}

impl View {
    pub fn new(ctx: &Context) -> Self {
        let mut view = Self::default();
        view.refresh(ctx);
        view
    }

    fn refresh(&mut self, ctx: &Context) {
        self.pending = Some((
            "Reading solutions…",
            Job::start(ctx, || {
                files::list().map(|rows| Update::List(rows, Pin::load()))
            }),
        ));
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
            || self.export.is_some()
            || self.review.is_some()
            || self.shared.is_some()
    }

    pub fn poll(&mut self, ui: &Ui) -> Option<(Setup, Study)> {
        let result = self.pending.as_ref()?.1.poll(ui.ctx())?;
        self.pending = None;
        self.error = None;
        self.receipt = None;
        match result {
            Ok(Update::Study(study)) => return Some(*study),
            Ok(Update::Drill(drill)) => {
                self.drill = Some(drill);
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to solutions")));
            }
            Ok(Update::List(rows, pin)) => {
                self.rows = rows;
                self.pin = pin;
            }
            Ok(Update::Pinned(pin, slot)) => {
                let (note, next) = if pin == Pin::Empty {
                    (
                        "Unpinned from Home. Your solution is still here.",
                        "Pin for practice",
                    )
                } else {
                    (
                        "Pinned to Home for five questions. Your Study stays open.",
                        "Unpin",
                    )
                };
                self.pin = pin;
                self.receipt = Some(note.into());
                self.focus_slot = Some((slot, next));
            }
            Ok(Update::Review(file)) => self.export = Some(export::Review::new(*file)),
            Ok(Update::File(file)) => self.review = Some(review::Review::saved(file)),
            Ok(Update::SharedDrill(drill)) => self.shared = Some(drill),
            Ok(Update::Exported) => {
                self.receipt =
                    Some("Exported a private .wsol copy. Your saved solution is unchanged.".into())
            }
            Err(e) => self.error = Some(e),
        }
        None
    }

    pub fn suspend(&mut self) -> Option<Box<SavedDrill>> {
        self.drill
            .take()
            .filter(|d| d.session.saved_position().is_some())
    }

    pub fn resume(ui: &Ui, drill: Box<SavedDrill>) -> Self {
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Key { .. })));
        if let Some(id) = drill.focus {
            ui.memory_mut(|m| m.request_focus(id));
        }
        Self {
            drill: Some(drill),
            ..Self::default()
        }
    }

    pub fn show_drill(&mut self, ui: &mut Ui, body: Rect) -> bool {
        let Some(drill) = &mut self.drill else {
            return false;
        };
        let active = drill.session.saved_position().is_some();
        let main = if active && ui.max_rect().width() < 1150. {
            body
        } else {
            let side = body.with_max_x(body.left() + 266.);
            panel(ui, side);
            let mut child = ui.new_child(UiBuilder::new().max_rect(side.shrink(18.)));
            ScrollArea::vertical().show(&mut child, |left| source(left, drill));
            body.with_min_x(side.right() + 12.)
        };
        let pause = drill
            .session
            .show_saved(ui, main, active.then_some(drill.name.as_str()));
        // Tabbing through the rail or typing in Find must not replace the last drill control.
        if ui.is_enabled()
            && let Some(id) = ui.memory(|m| m.focused())
            && ui
                .ctx()
                .read_response(id)
                .is_some_and(|r| r.layer_id != ui.layer_id() || body.intersects(r.rect))
        {
            drill.focus = Some(id);
        }
        pause
    }

    pub fn blind_status(&self, ui: &Ui, area: Rect) -> bool {
        let Some(drill) = self.drill.as_ref().filter(|d| d.session.blind_drill()) else {
            return false;
        };
        let met = drill.session.study.stopped == wsolver::Stop::Target;
        let status = if met { "Target met" } else { "Ungraded" };
        heading(
            ui,
            area.left_center(),
            status,
            14.,
            if met { MINT } else { GOLD },
        );
        if ui.max_rect().width() >= 1150. {
            readout(ui, area, "saved target", || status.into());
            return true;
        }
        let b = button_response(
            ui,
            area.shrink2(vec2(0., 5.)).with_min_x(area.right() - 106.),
            "Drill info",
            None,
        );
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                b.enabled(),
                format!("Drill info. {status}. Resume from Home in this window."),
            )
        });
        let id = Popup::default_response_id(&b);
        if b.clicked()
            || (Popup::is_id_open(ui.ctx(), id) && ui.input(|i| i.key_pressed(Key::Escape)))
        {
            b.request_focus();
        } else if !b.has_focus() {
            Popup::close_id(ui.ctx(), id);
        }
        Popup::from_toggle_button_response(&b)
            .accessible_name("Drill info")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(18)
                    .corner_radius(12)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(|ui| {
                ui.set_width(328.);
                source(ui, drill);
            });
        true
    }

    pub fn practice_study(&self) -> Option<&Study> {
        self.drill.as_ref().map(|d| &d.session.study)
    }

    pub fn back(&mut self, ui: &Ui, area: Rect) -> bool {
        let escape = ui.is_enabled()
            && ui.memory(|m| m.top_modal_layer().is_none())
            && !ui.ctx().text_edit_focused()
            && !Popup::is_any_open(ui.ctx())
            && ui.input(|i| i.key_pressed(Key::Escape));
        if (button(ui, area, "Back to solutions", None) || escape) && !repeating(ui) {
            self.focus_slot = self.drill.as_ref().map(|drill| (drill.slot, "Drill here"));
            // Home restores just one file. Load the shelf only on return.
            if self.rows.is_empty() {
                self.refresh(ui.ctx());
            }
            return true;
        }
        false
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        busy: bool,
        limits: &mut limits::Panel,
        paused: Option<&SavedDrill>,
    ) {
        if let Some(review) = &mut self.review {
            if let Some(result) = review.show(ui.ctx(), limits) {
                self.review = None;
                self.focus_review = self.focus_slot.is_none();
                match result {
                    Ok(Some(kept)) => {
                        self.rows = kept.rows;
                        self.focus_review = false;
                        let visible = self
                            .filters
                            .matches(&self.rows)
                            .iter()
                            .any(|row| row.slot == kept.slot);
                        let note = if kept.added {
                            "Added to Library"
                        } else {
                            "Already in Library · No copy added"
                        };
                        let action = if visible {
                            self.focus_slot = Some((kept.slot, "Drill here"));
                            "Choose Drill here to practise."
                        } else {
                            self.focus_review = true;
                            "Choose Reset to see it."
                        };
                        self.receipt =
                            Some(format!("{note}   ·   File {:02}   ·   {action}", kept.slot));
                    }
                    Err(error) => self.error = Some(error),
                    Ok(None) => {}
                }
                ui.ctx().request_discard("Return to saved solutions");
            }
            return;
        }
        if let Some(drill) = &mut self.shared {
            if drill.show(ui.ctx()) {
                self.shared = None;
                ui.ctx().request_discard("Back to saved solutions");
            }
            return;
        }
        if let Some(review) = &mut self.export {
            if let Some(result) = review.show(ui.ctx()) {
                let review = self.export.take().unwrap();
                self.focus_slot = Some((review.file.slot(), "Export…"));
                match result {
                    Ok(Some(destination)) => {
                        self.pending = Some((
                            "Writing private copy…",
                            Job::start(ui.ctx(), move || {
                                review.file.export(review.name, destination)?;
                                Ok(Update::Exported)
                            }),
                        ));
                    }
                    Ok(None) => {
                        self.receipt = Some("Export cancelled. No file was written.".into())
                    }
                    Err(error) => self.error = Some(error),
                }
                ui.ctx().request_discard("Return to saved solutions");
            }
            return;
        }
        let size = vec2(body.width().min(1300.), body.height());
        let r = Rect::from_center_size(body.center(), size).shrink(12.);
        let p = r.left_top();
        heading(ui, p + vec2(0., 18.), "Saved solutions", 27., TEXT);
        let can_review = cfg!(target_os = "macos") && !busy;
        if can_review {
            let clicked = button(
                ui,
                rect(r.right() - 262., p.y, 144., 36.),
                REVIEW,
                Some(MINT),
            );
            if std::mem::take(&mut self.focus_review) {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(REVIEW)));
            }
            if clicked && self.pending.is_none() && !repeating(ui) {
                self.receipt = None;
                self.error = None;
                match review::Review::start(ui.ctx()) {
                    Ok(review) => self.review = Some(review),
                    Err(e) => self.error = Some(e),
                }
                return;
            }
        }
        if button(ui, rect(r.right() - 108., p.y, 108., 36.), "Refresh", None) {
            self.refresh(ui.ctx());
        }
        let n = self.rows.len();
        let changed = n > 0
            && self
                .filters
                .show(ui, rect(p.x, p.y + 78., r.width(), 38.), &self.rows);
        if changed {
            self.receipt = None;
        }
        let matches = self.filters.matches(&self.rows);
        let count = matches.len();
        right(
            ui,
            r.right_top() + vec2(if can_review { -280. } else { -126. }, 18.),
            format!("{count} shown   ·   {n} of {} on this Mac", files::SLOTS),
            14.,
            MUTED,
        );
        let (note, color) = if let Some((status, _)) = &self.pending {
            (*status, MINT)
        } else if let Some(error) = &self.error {
            (error.as_str(), CORAL)
        } else if let Some(receipt) = self.receipt.as_deref() {
            (receipt, MINT)
        } else if !matches.iter().any(|entry| entry.preview.is_some()) {
            (
                "Search by name or board. Refresh to check files on this Mac.",
                MUTED,
            )
        } else if busy {
            ("Wait for Study to finish before opening a solution.", GOLD)
        } else {
            (
                "Drill here starts five questions. Shared solutions stay separate from Study and Practice history.",
                MUTED,
            )
        };
        row_label(
            ui,
            rect(p.x, p.y + 43., r.width(), 24.),
            RichText::new(note).size(15.).color(color),
        );
        let area = r.with_min_y(p.y + if n == 0 { 86. } else { 130. });
        if n == 0 {
            panel(ui, area);
            if !self.busy() && self.error.is_none() {
                let at = area.center() - vec2(185., 48.);
                heading(ui, at, "Keep a decision for later", 22., TEXT);
                paragraph(
                    ui,
                    Rect::from_min_size(at + vec2(0., 26.), vec2(375., 100.)),
                    "After solving in Study, choose Save spot and check “Include solved results”. The setup and strategy stay together on this Mac.",
                    MUTED,
                );
            }
            return;
        }
        if matches.is_empty() {
            panel(ui, area);
            let at = area.center() - vec2(172., 22.);
            heading(ui, at, "No matching solutions", 22., TEXT);
            label(
                ui,
                at + vec2(0., 32.),
                "Try another name or board, or choose Reset.",
                15.,
                MUTED,
            );
            return;
        }
        let mut list = ui.new_child(UiBuilder::new().id_salt("solutions").max_rect(area));
        list.shrink_clip_rect(area);
        let mut scroll = ScrollArea::vertical();
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show(&mut list, |ui| {
            for entry in matches {
                ui.push_id((entry.slot, entry.revision), |ui| {
                    let (_, row) = ui.allocate_space(vec2(area.width() - 14., 111.));
                    let row = row.with_max_y(row.bottom() - 10.);
                    preview(ui, row, entry);
                    let y = row.center().y - 41.;
                    if !busy && let Some(preview) = &entry.preview {
                        let open = rect(row.right() - 224., y, 96., 36.);
                        let shared = preview.shared;
                        let pin_label = if self.pin.matches(entry) {
                            "Unpin"
                        } else if self.pin == Pin::Empty {
                            "Pin for practice"
                        } else {
                            "Replace pin"
                        };
                        let pin = !shared
                            && button(
                                ui,
                                rect(row.right() - 372., row.center().y - 17., 138., 34.),
                                pin_label,
                                self.pin.matches(entry).then_some(GOLD),
                            );
                        let open_label = if shared { "Review" } else { "Reopen" };
                        let reopen = button(ui, open, open_label, None);
                        let drill = button(
                            ui,
                            rect(row.right() - 118., y, 102., 36.),
                            "Drill here",
                            Some(MINT),
                        );
                        let export = !shared
                            && cfg!(target_os = "macos")
                            && button(
                                ui,
                                rect(row.right() - 224., y + 46., 96., 36.),
                                "Export…",
                                None,
                            );
                        if (reopen || drill || export || pin)
                            && self.pending.is_none()
                            && !repeating(ui)
                        {
                            let selected = entry.clone();
                            if drill && !shared {
                                self.replace = Some(selected);
                                return;
                            }
                            if pin {
                                self.focus_slot = Some((entry.slot, pin_label));
                            } else if shared {
                                self.focus_slot = Some((
                                    entry.slot,
                                    if drill { "Drill here" } else { open_label },
                                ));
                            }
                            let previous = self.pin.clone();
                            let prior = limits.take_job();
                            let load = Job::start(ui.ctx(), move || {
                                if let Some(job) = prior {
                                    let _ = job.recv();
                                }
                                if pin {
                                    let target =
                                        (!previous.matches(&selected)).then_some(&selected);
                                    return previous
                                        .change(target)
                                        .map(|p| Update::Pinned(p, selected.slot));
                                }
                                if shared {
                                    let file = files::portable::stored(&selected)?;
                                    return if drill {
                                        shared::Drill::new(file).map(Update::SharedDrill)
                                    } else {
                                        Ok(Update::File(file))
                                    };
                                }
                                if export {
                                    return files::prepare(selected)
                                        .map(Box::new)
                                        .map(Update::Review);
                                }
                                files::reopen(&selected).map(Box::new).map(Update::Study)
                            });
                            let note = if pin {
                                "Updating Home…"
                            } else {
                                "Checking saved results…"
                            };
                            self.pending = Some((note, load));
                        }
                    }
                    let remove = rect(row.right() - 118., y + 46., 102., 36.);
                    if entry.revision.is_some()
                        && button(ui, remove, "Delete", None)
                        && self.pending.is_none()
                    {
                        self.confirm = Some(entry.clone());
                    }
                    for id in [
                        "Reopen",
                        "Review",
                        "Drill here",
                        "Export…",
                        "Delete",
                        "Unpin",
                        "Pin for practice",
                        "Replace pin",
                    ] {
                        if let Some(action) = ui.ctx().read_response(ui.make_persistent_id(id))
                            && action.has_focus()
                        {
                            outline(ui, action.rect.expand(3.), 10, TEXT);
                            if action.gained_focus() {
                                ui.scroll_to_rect(row, None);
                            }
                        }
                    }
                    // Restore focus after reading the row responses, which clear it on outside clicks.
                    if let Some((slot, action)) = self.focus_slot
                        && slot == entry.slot
                        && self.pending.is_none()
                    {
                        self.focus_slot = None;
                        ui.scroll_to_rect(row, None);
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(action)));
                    }
                });
            }
        });
        if let Some(next) = &self.replace
            && let Some(start) = paused.map_or(Some(true), |previous| {
                replace_drill(ui.ctx(), previous, next)
            })
        {
            let next = self.replace.take().unwrap();
            self.focus_slot = Some((next.slot, "Drill here"));
            if start && !busy {
                let prior = limits.take_job();
                self.pending = Some((
                    "Checking saved results…",
                    Job::start(ui.ctx(), move || {
                        if let Some(job) = prior {
                            let _ = job.recv();
                        }
                        SavedDrill::load(next).map(Update::Drill)
                    }),
                ));
            }
        }
        if let Some(entry) = &self.confirm
            && let Some(delete) = confirm(ui.ctx(), entry)
        {
            if delete {
                let selected = entry.clone();
                self.pending = Some((
                    "Deleting solution…",
                    Job::start(ui.ctx(), move || {
                        files::delete(&selected).map(|rows| Update::List(rows, Pin::load()))
                    }),
                ));
            }
            self.confirm = None;
        }
    }
}

fn source(left: &mut Ui, drill: &SavedDrill) {
    let study = &drill.session.study;
    let spot = study.solved.tree().spot();
    let active = drill.session.saved_position().is_some();
    let kind = if active {
        "Saved drill"
    } else {
        "Saved solution"
    };
    left.label(
        RichText::new(format!("{kind}   ·   File {:02}", drill.slot))
            .color(MINT)
            .size(15.),
    );
    left.add_space(6.);
    left.add(Label::new(RichText::new(&drill.name).font(bold(18.))).truncate());
    left.add_space(8.);
    left.label(RichText::new(&drill.decision).size(16.));
    let count = drill.session.current().hands.len();
    let draws = if count == 1 {
        "One playable hand. It repeats.".into()
    } else {
        format!("{count} playable hands. Draws can repeat.")
    };
    left.label(RichText::new(draws).size(14.).color(MUTED));
    left.add_space(14.);
    left.label(RichText::new("Your Study stays open").font(bold(16.)));
    let note = if active {
        "Switch tabs and resume from Home in this window. End drill clears your place."
    } else {
        "Leaving Practice ends free play."
    };
    left.label(RichText::new(note).size(15.).color(MUTED));
    left.add_space(14.);
    left.separator();
    left.add_space(10.);
    left.label(RichText::new(solver(drill.method)).font(bold(16.)));
    left.add_space(8.);
    for (key, value) in [
        ("Starting pot", format!("{} bb", chips(spot.pot))),
        ("Stack", format!("{} bb", chips(spot.stack))),
        ("Rounds", study.iterations.to_string()),
        ("Locks", spot.locks.len().to_string()),
    ] {
        left.horizontal(|ui| {
            ui.label(RichText::new(key).color(MUTED).size(14.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(value).size(14.));
            });
        });
    }
}

fn preview(ui: &mut Ui, row: Rect, entry: &Entry) {
    panel(ui, row);
    let center = row.center().y;
    let x = row.left() + 20.;
    let Some(preview) = &entry.preview else {
        let title = format!("Unreadable solution · File {:02}", entry.slot);
        heading(ui, pos2(x, center - 12.), title, 17., CORAL);
        let note = if entry.revision.is_some() {
            "This copy is damaged or incompatible. You can delete it here."
        } else {
            "Check the file type, size and permissions in the Solutions folder, then refresh."
        };
        label(ui, pos2(x, center + 14.), note, 14., MUTED);
        return;
    };
    for (i, &c) in preview.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * 42., center - 38., 37., 54.), c);
    }
    let kib = entry.size as f64 / 1024.;
    let size = if kib >= 1024. {
        format!("{:.2} MiB", kib / 1024.)
    } else {
        format!("{kib:.1} KiB")
    };
    label(
        ui,
        pos2(x, center + 33.),
        format!(
            "File {:02}   ·   {}   ·   {size}",
            entry.slot, preview.street
        ),
        14.,
        MUTED,
    );
    if preview.shared {
        let badge = rect(row.right() - 224., center + 5., 96., 36.);
        ui.put(
            badge,
            Label::new(RichText::new("From file").color(GOLD).font(bold(14.))),
        );
    }
    let title = rect(x + 230., center - 43., row.right() - 240. - x - 230., 27.);
    right(ui, title.right_center(), solver(preview.method), 15., MINT);
    row_label(
        ui,
        title.with_max_x(title.right() - 164.),
        RichText::new(&preview.name).font(bold(18.)).color(TEXT),
    );
    row_label(
        ui,
        title
            .translate(vec2(0., 30.))
            .with_max_x(row.right() - if preview.shared { 240. } else { 380. }),
        RichText::new(&preview.decision).size(15.).color(TEXT),
    );
    row_label(
        ui,
        title.translate(vec2(0., 59.)),
        RichText::new(&preview.amounts).size(14.).color(MUTED),
    );
}

fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events
            .iter()
            .any(|e| matches!(e, Event::Key { repeat: true, .. }))
    })
}

fn frequency(p: f64) -> String {
    if p > 0. && p < 0.0005 {
        "<0.1%".into()
    } else if p < 1. && p > 0.9995 {
        ">99.9%".into()
    } else {
        format!("{:.1}%", 100. * p)
    }
}

fn solver(method: Option<&str>) -> String {
    method.map_or_else(|| "Native".into(), |m| format!("Compact {m}"))
}

fn replace_drill(ctx: &Context, previous: &SavedDrill, next: &Entry) -> Option<bool> {
    let modal = Modal::new(Id::unique("replace saved drill"))
        .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL))
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(490., 234.));
            let (number, size) = previous.session.saved_position()?;
            heading(ui, r.min + vec2(0., 14.), "Start a new drill?", 23., TEXT);
            label(
                ui,
                r.min + vec2(0., 52.),
                format!("This ends your paused drill at question {number} of {size}."),
                16.,
                TEXT,
            );
            for (y, kind, slot, name) in [
                (74., "Paused", previous.slot, &previous.name),
                (112., "New", next.slot, &next.preview.as_ref()?.name),
            ] {
                row_label(
                    ui,
                    rect(r.left(), r.top() + y, r.width(), 32.),
                    RichText::new(format!("{kind}  ·  File {slot:02}  ·  {name}"))
                        .size(16.)
                        .color(TEXT),
                );
            }
            label(
                ui,
                r.min + vec2(0., 164.),
                "Cancel to keep your place. Resume it from Home.",
                15.,
                MUTED,
            );
            let y = r.bottom() - 38.;
            if button(ui, rect(r.right() - 270., y, 104., 38.), "Cancel", None) {
                return Some(false);
            }
            (button(
                ui,
                rect(r.right() - 154., y, 154., 38.),
                "Start new drill",
                Some(MINT),
            ) && !repeating(ui))
            .then_some(true)
        });
    modal
        .inner
        .or_else(|| modal.should_close().then_some(false))
}

fn confirm(ctx: &Context, entry: &Entry) -> Option<bool> {
    let frame = Frame::new().inner_margin(24).corner_radius(16).fill(PANEL);
    let modal = Modal::new(Id::unique("delete solution"))
        .frame(frame)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(442., 210.));
            heading(
                ui,
                r.min + vec2(0., 12.),
                "Delete saved solution?",
                23.,
                TEXT,
            );
            let name = entry
                .preview
                .as_ref()
                .map_or("Unreadable solution", |p| p.name.as_str());
            let title = rect(r.left(), r.top() + 37., r.width(), 26.);
            row_label(ui, title, RichText::new(name).font(bold(17.)).color(TEXT));
            let mut file = format!("File {:02}", entry.slot);
            if let Some(p) = &entry.preview {
                file.push_str(&format!("   ·   {}   ·   {}", p.street, solver(p.method)));
            }
            label(ui, r.min + vec2(0., 78.), file, 15., MUTED);
            paragraph(
                ui,
                r.with_min_y(r.top() + 106.),
                "This removes the file and its results from this Mac. This cannot be undone.",
                TEXT,
            );
            let y = r.bottom() - 40.;
            if button(ui, rect(r.right() - 265., y, 100., 40.), "Cancel", None) {
                return Some(false);
            }
            let remove = rect(r.right() - 150., y, 150., 40.);
            button(ui, remove, "Delete solution", Some(CORAL)).then_some(true)
        });
    modal
        .inner
        .or_else(|| modal.should_close().then_some(false))
}
