use super::{
    Index, Item, Setup, Study, deep, flop, parse_board,
    practice::{self, Drill},
    report, river,
};
use crate::desktop::{Session, paint::*};
use eframe::egui::*;
use std::{
    hash::{BuildHasher, RandomState},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

const HEADS_UP: &str = "20 bb · Heads-up";
const SIX_MAX: &str = "100 bb · Six-handed";
const SIZE: usize = 6;
const POTS: [&str; 2] = ["Raised pot", "Limped pot"];
const ROWS: [(usize, &str); SIZE] = [
    (0, "Ace high"),
    (3, "Connected"),
    (4, "All clubs"),
    (5, "Paired"),
    (1, "After the flop"),
    (2, "After the turn"),
];

const FLOPS: [(usize, &str); 3] = [(0, "Ace high"), (1, "Connected"), (2, "Paired")];

pub(super) fn heads_up() -> Result<&'static Index, &'static str> {
    static INDEX: OnceLock<Result<Index, &'static str>> = OnceLock::new();
    INDEX.get_or_init(Index::read).as_ref().map_err(|&e| e)
}

const PRACTICE: &str = "Practice facing a bet";

enum Loaded {
    Open(Box<(Setup, Study)>),
    Play(Drill),
    Report(Box<report::Comparison>),
    Compare(river::Lesson),
    Quote(Box<flop::Preview>),
}

#[derive(Clone, Copy)]
enum Task {
    Inspect(usize),
    Report,
    Train,
    Practice,
    Compare,
    Open,
    Quote(flop::Request),
}

struct Job {
    task: Task,
    cancel: Arc<AtomicBool>,
    worker: thread::JoinHandle<Result<Loaded, String>>,
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::desktop) enum Start {
    Gallery,
    Report,
    Practice,
}

#[derive(Default)]
pub(in crate::desktop) struct Book {
    visible: bool,
    on_entry: Option<Task>,
    selected: usize,
    six_max: bool,
    deep_row: usize,
    focus_entry: bool,
    error: Option<String>,
    job: Option<Job>,
    drill: Option<Drill>,
    lesson: Option<river::Lesson>,
    report: Option<Box<report::Comparison>>,
    // Moved out of the modal when going back to the gallery, never cloned.
    closed: Option<Box<report::Comparison>>,
    focus_practice: Option<&'static str>,
    picker: Option<flop::Picker>,
    focus_picker: bool,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Book {
    // A closed, fully measured comparison can be resumed from Home or Library
    // after opening a row. Never carry a modal or active worker across tabs.
    pub(in crate::desktop) fn leave(&mut self) {
        if self.visible || self.job.is_some() || (self.report.is_none() && self.closed.is_none()) {
            *self = Self::default();
        }
    }

    fn cancel(&self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(in crate::desktop) fn open_from_find(&mut self, start: Start) {
        self.visible = true;
        self.on_entry = None;
        if start == Start::Gallery {
            self.report = None;
            self.closed = None;
        } else if let Some(report) = &mut self.report {
            report.open_view(start == Start::Practice);
        } else {
            self.on_entry = Some(if start == Start::Practice {
                Task::Train
            } else {
                Task::Report
            });
        }
    }

    pub(in crate::desktop) const ENTRY: &str = "Ready cash";

    pub(in crate::desktop) fn entry(&mut self, ui: &Ui, area: Rect) {
        let entry = button_response(ui, area, Self::ENTRY, Some(GOLD));
        entry.widget_info(|| WidgetInfo::labeled(Role::Button, true, Self::ENTRY));
        self.handle_entry(entry);
    }

    pub(in crate::desktop) fn handle_entry(&mut self, entry: Response) {
        if std::mem::take(&mut self.focus_entry) {
            entry.request_focus();
        }
        let entry = entry.on_hover_text("Explore 20 bb heads-up and 100 bb six-handed starts.");
        if entry.clicked()
            && !entry.ctx.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
            })
        {
            self.visible = true;
        }
    }

    pub(in crate::desktop) fn show(
        &mut self,
        ui: &Ui,
        busy: bool,
        live: bool,
    ) -> Option<(Setup, Option<Session>)> {
        if !self.visible {
            if self
                .job
                .as_ref()
                .is_some_and(|job| job.worker.is_finished())
            {
                self.job = None;
            }
            return None;
        }
        // Resolve the shortcut here, where live and in-flight Study work are known.
        if let Some(task) = self.on_entry.take()
            && !busy
            && !live
            && self.job.is_none()
        {
            self.start(ui, task);
        }
        let entering = ui.memory(|m| m.top_modal_layer().is_none());
        let pending = self
            .job
            .as_ref()
            .filter(|j| !j.cancel.load(Ordering::Relaxed))
            .map(|j| j.task);
        let practicing = self.drill.is_some() || matches!(pending, Some(Task::Practice));
        let comparing = self.lesson.is_some() || matches!(pending, Some(Task::Compare));
        let reporting = self.picker.is_none()
            && (self.report.is_some() || matches!(pending, Some(Task::Report | Task::Train)));
        let mut accept = false;
        let modal = Modal::new(ui.make_persistent_id("cash picker"))
            .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(890., 596.));
                if reporting {
                    if let Some(report) = self.report.as_deref_mut()
                        && report.inspecting()
                    {
                        if let Some(i) =
                            report.preview(ui, r, self.job.is_some(), self.error.as_deref())
                        {
                            self.start(ui, Task::Inspect(i));
                        }
                    } else if let Some(cards) = report::show(
                        ui,
                        r,
                        self.report.as_deref_mut(),
                        matches!(pending, Some(Task::Train)),
                    ) {
                        let train = self.report.as_ref().is_some_and(|report| report.training);
                        self.picker = Some(flop::Picker::filtered(
                            self.family(),
                            self.selected / SIZE == 0,
                            cards,
                            train,
                        ));
                        self.error = None;
                        ui.ctx().request_discard("Open the selected flop");
                    }
                    return;
                }
                if comparing {
                    river::show(ui, r, self.lesson.as_mut());
                    return;
                }
                if practicing {
                    practice::show(ui, r, POTS[self.selected / SIZE], self.drill.as_mut());
                    return;
                }
                if let Some(picker) = &mut self.picker {
                    let old = picker.request;
                    accept = picker.show(ui, r, self.error.as_deref());
                    if old != picker.request {
                        if let Some(job) = &self.job {
                            job.cancel.store(true, Ordering::Relaxed);
                        }
                        self.error = None;
                    }
                    if self.job.is_none()
                        && self.error.is_none()
                        && picker.preview.is_none()
                        && let Some(request) = picker.request
                    {
                        self.start(ui, Task::Quote(request));
                    }
                    return;
                }
                heading(ui, r.left_top() + vec2(0., 18.), Self::ENTRY, 26., TEXT);
                for (i, title) in [HEADS_UP, SIX_MAX].into_iter().enumerate() {
                    let active = self.six_max == (i == 1);
                    let tab = rect(r.left() + 168. + 184. * i as f32, r.top(), 175., 36.);
                    let response = keyed_button(ui, tab, title, active.then_some(BLUE), title);
                    response.widget_info(|| {
                        WidgetInfo::selected(Role::RadioButton, true, active, title)
                    });
                    if active && entering && !ui.input(|i| i.pointer.any_click()) {
                        response.request_focus();
                    }
                    if !active && response.clicked() && !practice::repeating(ui) {
                        self.six_max = i == 1;
                        self.changed(ui);
                        return;
                    }
                }
                let info = "Blinds 0.5 / 1 bb   ·   No rake";
                label(ui, r.min + vec2(557., 18.), info, 15., MUTED);
                readout(
                    ui,
                    rect(r.left() + 551., r.top(), 230., 36.),
                    "cash blinds",
                    || info.into(),
                );
                if button(ui, rect(r.right() - 90., r.top(), 90., 36.), "Cancel", None)
                    && !practice::repeating(ui)
                {
                    ui.close();
                }
                if let Err(message) = self.content(ui, r, busy, live) {
                    let area = r.with_min_y(r.top() + 70.);
                    paragraph(ui, area, message, CORAL);
                    readout(ui, area, "cash error", || message.into());
                }
            });
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |node| node.set_hidden());
        let close = modal.should_close();
        if close
            && reporting
            && !busy
            && !live
            && self.report.as_mut().is_some_and(|report| report.back(ui))
        {
            self.cancel();
            self.error = None;
            return None;
        }
        if close && !busy && !live && self.drill.as_mut().is_some_and(|d| d.back_to_recap(ui)) {
            return None;
        }
        if close || busy || live {
            self.cancel();
            if reporting {
                let train = matches!(pending, Some(Task::Train))
                    || self.report.as_deref().is_some_and(|r| r.training);
                self.closed = self.report.take().filter(|_| !busy && !live);
                self.focus_practice = Some(if train { report::TRAIN } else { report::ENTRY });
                ui.ctx().request_repaint();
            } else if practicing || comparing {
                self.drill = None;
                self.lesson = None;
                self.focus_practice = Some(if comparing { river::ENTRY } else { PRACTICE });
                ui.ctx().request_repaint();
            } else if self.picker.take().is_some() {
                self.error = None;
                self.focus_picker = self.report.is_none();
                ui.ctx().request_repaint();
            } else if close {
                self.visible = false;
                self.error = None;
                self.focus_entry = true;
                ui.ctx().request_repaint();
            }
            return None;
        }
        if accept {
            let result = self.picker.take()?.take()?;
            self.visible = false;
            return Some((result.0, result.1.map(|s| Session::new(s, None))));
        }
        let job = self.job.as_ref()?;
        if !job.worker.is_finished() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            return None;
        }
        let job = self.job.take()?;
        ui.ctx().request_repaint();
        let result = job.worker.join();
        if job.cancel.load(Ordering::Relaxed) {
            return None;
        }
        match result.unwrap_or_else(|_| Err("Couldn’t load Ready cash. Try again.".into())) {
            Ok(Loaded::Open(result)) => {
                let (setup, session) = if let Task::Inspect(i) = job.task {
                    match self.report.as_mut()?.enter(i, *result) {
                        Ok(pair) => pair,
                        Err(e) => {
                            self.error = Some(e.into());
                            return None;
                        }
                    }
                } else {
                    (result.0, Session::new(result.1, None))
                };
                self.visible = false;
                Some((setup, Some(session)))
            }
            Ok(Loaded::Quote(preview)) => {
                let picker = self.picker.as_mut()?;
                if picker.request == Some(preview.request) {
                    picker.preview = Some(preview);
                }
                None
            }
            Ok(Loaded::Compare(lesson)) => {
                self.lesson = Some(lesson);
                None
            }
            Ok(Loaded::Report(mut report)) => {
                report.training = matches!(job.task, Task::Train);
                self.report = Some(report);
                None
            }
            Ok(Loaded::Play(drill)) => {
                self.drill = Some(drill);
                None
            }
            Err(message) => {
                self.error = Some(message);
                self.focus_practice = match job.task {
                    Task::Practice => Some(PRACTICE),
                    Task::Report => Some(report::ENTRY),
                    Task::Train => Some(report::TRAIN),
                    Task::Compare => Some(river::ENTRY),
                    _ => None,
                };
                None
            }
        }
    }

    fn changed(&mut self, ui: &Ui) {
        self.closed = None;
        self.cancel();
        self.error = None;
        ui.ctx().request_discard("Select a cash study");
    }

    fn start(&mut self, ui: &Ui, task: Task) {
        if let Some(mut report) = self.closed.take()
            && matches!(task, Task::Report | Task::Train)
        {
            report.training = matches!(task, Task::Train);
            self.report = Some(report);
            self.error = None;
            ui.ctx()
                .request_discard("Return to the same cash selection");
            return;
        }
        let selected = self.selected;
        let deep_row = self.six_max.then_some(self.deep_row);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let destination = if let Task::Quote(request) = task
            && self
                .picker
                .as_ref()
                .is_some_and(|p| p.original == Some(request))
        {
            self.report.as_ref().map(|r| r.destination().clone())
        } else {
            None
        };
        self.error = None;
        match thread::Builder::new().spawn(move || match task {
            Task::Compare => river::load(heads_up()?, selected, &flag).map(Loaded::Compare),
            Task::Quote(request) => request.prepare(&flag, destination).map(Loaded::Quote),
            Task::Report | Task::Train | Task::Practice => {
                let base = selected / SIZE * SIZE;
                let boards = std::array::from_fn(|i| base + ROWS[i].0);
                if matches!(task, Task::Report | Task::Train) {
                    if let Some(i) = deep_row {
                        return report::load_deep(i, &flag).map(Loaded::Report);
                    }
                    return report::load(heads_up()?, boards, base == 0, &flag).map(Loaded::Report);
                }
                let seed = RandomState::new().hash_one(());
                practice::deal(heads_up()?, boards, seed, &flag).map(Loaded::Play)
            }
            Task::Inspect(i) => match deep_row {
                Some(_) => deep::Index::get()?.open(i),
                None => heads_up()?.open(i),
            }
            .map(|pair| Loaded::Open(Box::new(pair)))
            .map_err(String::from),
            Task::Open => match deep_row {
                Some(row) => deep::Index::get()?.open(row),
                None => heads_up()?.open(selected),
            }
            .map(|s| Loaded::Open(Box::new(s)))
            .map_err(String::from),
        }) {
            Ok(worker) => {
                self.job = Some(Job {
                    task,
                    cancel,
                    worker,
                })
            }
            Err(_) => self.error = Some("Couldn’t start loading. Go back and try again.".into()),
        }
        ui.ctx().request_repaint();
    }

    fn select<S>(
        &mut self,
        ui: &Ui,
        r: Rect,
        items: &[Item<S>],
        pots: [&'static str; 2],
        rows: &[(usize, &str)],
    ) -> bool {
        let area = |x, y, w, h| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let selected = if self.six_max {
            &mut self.deep_row
        } else {
            &mut self.selected
        };
        let previous = *selected;
        let size = rows.len();

        for (i, title) in pots.iter().enumerate() {
            let active = *selected / size == i;
            let tab = area(i as f32 * 189., 60., 180., 38.);
            let response = keyed_button(ui, tab, title, active.then_some(MINT), *title);
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, *title));
            if response.clicked() && !practice::repeating(ui) {
                *selected = i * size + *selected % size;
            }
        }
        for (i, (offset, title)) in rows.iter().enumerate() {
            let row = *selected / size * size + offset;
            let r = area(0., 110. + i as f32 * 59., 369., 52.);
            let cards = parse_board(&items[row].board).expect("checked cash board");
            let street = ["Flop", "Turn", "River"][cards.len() - 3];
            let texture = if self.six_max {
                ["Rainbow", "Two hearts", "Two clubs"][i]
            } else {
                street
            };
            let active = *selected == row;
            let response = hit(ui, r, ("cash board", self.six_max, i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    true,
                    active,
                    format!("{title} · {texture} · {}", card_names(&cards)),
                )
            });
            ui.painter()
                .rect_filled(r, 9, if active { rgb(24, 57, 61) } else { WELL });
            let hot = response.hovered() || response.has_focus();
            outline(
                ui,
                r,
                9,
                if hot {
                    TEXT
                } else if active {
                    MINT
                } else {
                    LINE
                },
            );
            for (j, c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(r.left() + 10. + j as f32 * 32., r.top() + 6., 28., 38.),
                    *c,
                );
            }
            heading(
                ui,
                r.left_center() + vec2(if self.six_max { 120. } else { 185. }, 0.),
                title,
                15.,
                TEXT,
            );
            right(
                ui,
                r.right_center() - vec2(13., 0.),
                texture,
                13.,
                if active { MINT } else { MUTED },
            );
            if response.clicked() && !practice::repeating(ui) {
                *selected = row;
            }
        }

        if previous != *selected {
            self.changed(ui);
            return true;
        }
        false
    }

    fn train(&mut self, ui: &mut Ui, r: Rect, focus: Option<&str>) -> bool {
        let start = button_response(ui, r, report::TRAIN, Some(BLUE));
        start.widget_info(|| WidgetInfo::labeled(Role::Button, true, report::TRAIN));
        if focus == Some(report::TRAIN) {
            start.request_focus();
        } else if start
            .on_hover_text("Pick either seat and try five hands before seeing the answers.")
            .clicked()
            && !practice::repeating(ui)
        {
            self.start(ui, Task::Train);
            return true;
        }
        false
    }

    fn family(&self) -> Option<deep::Family> {
        self.six_max.then(|| {
            if deep::Family::BigBlind.rows().contains(&self.deep_row) {
                deep::Family::BigBlind
            } else {
                deep::Family::SmallBlind
            }
        })
    }

    fn other_flop(&mut self, ui: &mut Ui, r: Rect, family: Option<deep::Family>) -> bool {
        let pick = button_response(ui, r, flop::ENTRY, Some(BLUE));
        pick.widget_info(|| WidgetInfo::labeled(Role::Button, true, flop::ENTRY));
        if std::mem::take(&mut self.focus_picker) {
            pick.request_focus();
        } else if pick.clicked() && !practice::repeating(ui) {
            self.picker = Some(flop::Picker::new(family));
            self.error = None;
            ui.ctx().request_discard("Choose a cash flop");
            return true;
        }
        false
    }

    fn compare_flops(&mut self, ui: &mut Ui, r: Rect, focus: Option<&str>) -> bool {
        let compare = button_response(ui, r, report::ENTRY, Some(MINT));
        compare.widget_info(|| WidgetInfo::labeled(Role::Button, true, report::ENTRY));
        if focus == Some(report::ENTRY) {
            compare.request_focus();
        } else if compare.clicked() && !practice::repeating(ui) {
            self.start(ui, Task::Report);
            return true;
        }
        false
    }

    fn content(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        busy: bool,
        live: bool,
    ) -> Result<(), &'static str> {
        let p = r.min;
        let area = |x, y, w, h| Rect::from_min_size(p + vec2(x, y), vec2(w, h));
        let loading = self.job.is_some();
        let detail = area(402., 60., 488., 400.);
        ui.painter()
            .hline(r.x_range(), p.y + 475., Stroke::new(1., LINE));
        let hu = if self.six_max {
            let index = deep::Index::get()?;
            if self.select(ui, r, &index.items, ["BB vs BTN", "SB vs BTN"], &FLOPS) {
                return Ok(());
            }
            deep_details(ui, r, detail, &index.items[self.deep_row]);
            if !(live || busy || loading) {
                let focus = self.focus_practice.take();
                if self.compare_flops(ui, area(0., 486., 175., 42.), focus)
                    || self.train(ui, area(188., 486., 181., 42.), focus)
                    || self.other_flop(ui, area(382., 486., 213., 42.), self.family())
                {
                    return Ok(());
                }
            }
            None
        } else {
            let index = heads_up()?;
            if self.select(ui, r, &index.items, POTS, &ROWS) {
                return Ok(());
            }
            let item = &index.items[self.selected];
            details(ui, detail, item);
            Some(item)
        };
        if let Some(item) = hu
            && !(live || busy || loading)
        {
            let start = button_response(ui, area(0., 486., 188., 42.), PRACTICE, Some(GOLD));
            start.widget_info(|| WidgetInfo::labeled(Role::Button, true, PRACTICE));
            let focus = self.focus_practice.take();
            if self.compare_flops(ui, area(198., 486., 157., 42.), focus) {
                return Ok(());
            }
            let river = item.id == river::ITEM;
            if self.train(
                ui,
                area(365., 486., if river { 140. } else { 309. }, 42.),
                focus,
            ) {
                return Ok(());
            }
            if river {
                let compare =
                    button_response(ui, area(515., 486., 204., 42.), river::ENTRY, Some(MINT));
                compare.widget_info(|| WidgetInfo::labeled(Role::Button, true, river::ENTRY));
                if focus == Some(river::ENTRY) {
                    compare.request_focus();
                } else if compare.clicked() && !practice::repeating(ui) {
                    self.start(ui, Task::Compare);
                    return Ok(());
                }
            }
            let pick_x = if river { 729. } else { 688. };
            if self.other_flop(ui, area(pick_x, 486., 890. - pick_x, 42.), None) {
                return Ok(());
            }
            if focus == Some(PRACTICE) {
                start.request_focus();
            } else if start.clicked() && !practice::repeating(ui) {
                self.start(ui, Task::Practice);
                return Ok(());
            }
        }
        let note = if live {
            "Choose Refine live → End live in Study to open a result or practice."
        } else if busy {
            "Wait for the current Study task to finish."
        } else if loading {
            "Waiting for the saved result…"
        } else {
            "Opening replaces your current Study, including unsaved edits."
        };
        let message = self.error.as_deref().unwrap_or(note);
        heading(
            ui,
            p + vec2(0., 572.),
            message,
            15.,
            if self.error.is_some() { CORAL } else { GOLD },
        );
        readout(ui, area(0., 545., 660., 51.), "replace warning", || {
            message.to_owned()
        });
        if !(live || busy || loading || self.error.is_some())
            && button(ui, area(688., 550., 202., 46.), "Open in Study", Some(MINT))
            && !practice::repeating(ui)
        {
            self.start(ui, Task::Open);
        }
        Ok(())
    }
}

fn summary<S>(ui: &Ui, r: Rect, item: &Item<S>) -> String {
    let p = r.min;
    let at = |y| p + vec2(0., y);
    let cards = parse_board(&item.board).expect("checked cash board");
    for (i, &c) in cards.iter().enumerate() {
        card(ui, rect(p.x + i as f32 * 57., p.y, 50., 69.), c);
    }
    let gap = format!("Gap {:.4}% of pot", item.gap_pct);
    let rounds = format!("{} rounds  ·  0.1% goal", item.rounds);
    right(ui, r.right_top() + vec2(0., 22.), &gap, 19., MINT);
    right(ui, r.right_top() + vec2(0., 48.), &rounds, 14., MUTED);
    let chips = format!("Pot {} bb    ·    {} bb behind each", item.pot, item.stack);
    heading(ui, at(104.), &chips, 21., TEXT);
    format!("{chips}. {gap}. {rounds}.")
}

fn details(ui: &Ui, r: Rect, item: &Item) {
    let p = r.min;
    let at = |y| p + vec2(0., y);
    let cards = parse_board(&item.board).expect("checked cash board");
    let summary = summary(ui, r, item);
    let seats = "Big blind acts first. The button plays in position.";
    label(ui, at(132.), seats, 15., MUTED);
    let raised = item.id.starts_with("raise-");
    let pre = if raised {
        "Button raises to 2.5 bb. Big blind calls."
    } else {
        "Button limps. Big blind checks."
    };
    let flop = if raised {
        "Flop   ·   Big blind bets 2.5 bb. Button calls."
    } else {
        "Flop   ·   Both check."
    };
    let turn = if raised {
        "Turn   ·   Big blind checks. Button bets 5 bb. Big blind calls."
    } else {
        "Turn   ·   Big blind bets 1 bb. Button calls."
    };
    let mut line = pre.to_owned();
    if cards.len() >= 4 {
        line.push_str(&format!("\n{flop}"));
    }
    if cards.len() == 5 {
        line.push_str(&format!("\n{turn}"));
    }
    heading(ui, at(173.), "How you got here", 16., TEXT);
    paragraph(
        ui,
        r.with_min_y(p.y + 192.).with_max_y(p.y + 260.),
        &line,
        TEXT,
    );
    let bets = match cards.len() {
        3 => "Half pot on flop and turn, 75% on river, up to all-in. No raises.",
        4 => "Half pot on turn, 75% on river, up to all-in. No raises.",
        _ if raised => "The only bet is all-in for 10 bb.",
        _ => "Bet 3 bb (75% of the pot). No raises.",
    };
    heading(ui, at(270.), "Bet sizes", 16., TEXT);
    label(ui, at(298.), bets, 15., TEXT);
    let note = "The preflop chart assumes both players check to showdown. Each board was solved separately with the hands that reached it. Opening the result runs no new solve.";
    paragraph(ui, r.with_min_y(p.y + 343.), note, MUTED);
    readout(ui, r, "ready cash details", || {
        format!("{summary} {seats} {line} {bets} {note}")
    });
}

fn deep_details(ui: &Ui, r: Rect, detail: Rect, item: &Item<deep::Line>) {
    let info = Rect::from_min_size(r.min + vec2(0., 301.), vec2(369., 153.));
    panel(ui, info);
    heading(ui, info.min + vec2(15., 26.), "Assumed ranges", 17., GOLD);
    let assumptions = "Six players start with 100 bb each. Only the blind and button see this flop. Their starting hands use supplied weights. No preflop strategy was solved.";
    paragraph(
        ui,
        info.shrink(15.).with_min_y(info.top() + 47.),
        assumptions,
        TEXT,
    );
    readout(ui, info, "assumed ranges", || {
        format!("Assumed ranges. {assumptions}")
    });

    let summary = summary(ui, detail, item);
    let at = |y| detail.min + vec2(0., y);
    let line = &item.source;
    let seats = if line.postflop_seats[0] == "BB" {
        "Big blind (BB) acts first. Button (BTN) acts second."
    } else {
        "Small blind (SB) acts first. Button (BTN) acts second."
    };
    label(ui, at(132.), seats, 15., MUTED);
    heading(ui, at(175.), "Before the flop", 16., TEXT);
    label(ui, at(204.), &line.line, 15., TEXT);
    let matched = format!(
        "{} bb each + {} bb from the folded blind",
        line.matched_per_seat, line.dead_blind
    );
    label(ui, at(232.), &matched, 15., MUTED);
    heading(ui, at(277.), "Bet sizes", 16., TEXT);
    let bets = format!(
        "Flop  {} bb (50%)    ·    Turn  50%    ·    River  75% of pot",
        item.pot / 2.
    );
    label(ui, at(305.), &bets, 15., TEXT);
    let rules = "No raises. Bets at 95% of the stack or more go all-in.";
    label(ui, at(332.), rules, 15., MUTED);
    let scope = "Turn and river bets affect EV. Only flop decisions are saved.";
    label(ui, at(379.), scope, 15., MUTED);
    readout(ui, detail, "ready cash details", || {
        format!(
            "{summary} {seats} Before the flop. {}. {matched}. {bets}. {rules} {scope}",
            line.line
        )
    });

    let next = "Choose cards for a new study.";
    label(ui, r.min + vec2(618., 508.), next, 15., TEXT);
    readout(
        ui,
        r.with_min_x(r.left() + 618.)
            .with_min_y(r.top() + 480.)
            .with_max_y(r.top() + 535.),
        "cash next",
        || next.into(),
    );
}
