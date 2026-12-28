use super::{
    Index, Item, Setup, Study, flop, parse_board,
    practice::{self, Drill},
    river,
};
use crate::desktop::paint::*;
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

const PRACTICE: &str = "Practice facing a bet";

enum Loaded {
    Open(Box<(Setup, Study)>),
    Play(Drill),
    Compare(river::Lesson),
    Quote(Box<flop::Preview>),
}

#[derive(Clone, Copy)]
enum Task {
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

#[derive(Default)]
pub(in crate::desktop) struct Book {
    visible: bool,
    selected: usize,
    focus_entry: bool,
    error: Option<String>,
    job: Option<Job>,
    drill: Option<Drill>,
    lesson: Option<river::Lesson>,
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
    fn cancel(&self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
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
        if entry
            .on_hover_text("Browse solved studies, choose your own flop or practice facing a bet.")
            .clicked()
        {
            self.visible = true;
        }
    }

    pub(in crate::desktop) fn show(
        &mut self,
        ui: &Ui,
        busy: bool,
        live: bool,
    ) -> Option<(Setup, Option<Study>)> {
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
        static INDEX: OnceLock<Result<Index, &'static str>> = OnceLock::new();
        let index = INDEX.get_or_init(Index::read);
        let entering = ui.memory(|m| m.top_modal_layer().is_none());
        let pending = self
            .job
            .as_ref()
            .filter(|j| !j.cancel.load(Ordering::Relaxed))
            .map(|j| j.task);
        let practicing = self.drill.is_some() || matches!(pending, Some(Task::Practice));
        let comparing = self.lesson.is_some() || matches!(pending, Some(Task::Compare));
        let mut accept = false;
        let modal = Modal::new(ui.make_persistent_id("cash picker"))
            .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(890., 596.));
                if comparing {
                    river::show(ui, r, self.lesson.as_mut());
                    return;
                }
                if practicing {
                    practice::show(ui, r, POTS[self.selected / SIZE], self.drill.as_mut());
                    return;
                }
                if let Some(picker) = &mut self.picker
                    && let Ok(index) = index
                {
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
                        self.start(ui, index, Task::Quote(request));
                    }
                    return;
                }
                heading(ui, r.left_top() + vec2(0., 18.), Self::ENTRY, 26., TEXT);
                label(
                    ui,
                    r.left_top() + vec2(172., 18.),
                    "Heads-up Hold’em   ·   20 bb each   ·   Blinds 0.5 / 1   ·   No rake",
                    15.,
                    MUTED,
                );
                if button(ui, rect(r.right() - 90., r.top(), 90., 36.), "Cancel", None) {
                    ui.close();
                }
                match index {
                    Ok(index) => {
                        self.content(ui, r, index, busy, live);
                        if entering && !ui.input(|i| i.pointer.any_click()) {
                            ui.memory_mut(|m| {
                                m.request_focus(ui.make_persistent_id(POTS[self.selected / SIZE]))
                            });
                        }
                    }
                    Err(message) => paragraph(ui, r.with_min_y(r.top() + 70.), message, CORAL),
                }
            });
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |node| node.set_hidden());
        let close = modal.should_close();
        if close && !busy && !live && self.drill.as_mut().is_some_and(|d| d.back_to_recap(ui)) {
            return None;
        }
        if close || busy || live {
            self.cancel();
            if practicing || comparing {
                self.drill = None;
                self.lesson = None;
                self.focus_practice = Some(if comparing { river::ENTRY } else { PRACTICE });
                ui.ctx().request_repaint();
            } else if self.picker.take().is_some() {
                self.error = None;
                self.focus_picker = true;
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
            return Some(result);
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
                self.visible = false;
                Some((result.0, Some(result.1)))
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
            Ok(Loaded::Play(drill)) => {
                self.drill = Some(drill);
                None
            }
            Err(message) => {
                self.error = Some(message);
                self.focus_practice = match job.task {
                    Task::Practice => Some(PRACTICE),
                    Task::Compare => Some(river::ENTRY),
                    _ => None,
                };
                None
            }
        }
    }

    fn start(&mut self, ui: &Ui, index: &'static Index, task: Task) {
        let selected = self.selected;
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        self.error = None;
        match thread::Builder::new().spawn(move || match task {
            Task::Compare => river::load(index, selected, &flag).map(Loaded::Compare),
            Task::Quote(request) => request.prepare(index, &flag).map(Loaded::Quote),
            Task::Practice => {
                let base = selected / SIZE * SIZE;
                let boards = std::array::from_fn(|i| base + ROWS[i].0);
                let seed = RandomState::new().hash_one(());
                practice::deal(index, boards, seed, &flag).map(Loaded::Play)
            }
            Task::Open => index
                .open(selected)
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

    fn content(&mut self, ui: &mut Ui, r: Rect, index: &'static Index, busy: bool, live: bool) {
        let p = r.min;
        let area = |x, y, w, h| Rect::from_min_size(p + vec2(x, y), vec2(w, h));
        let previous = self.selected;
        let loading = self.job.is_some();
        for (i, title) in POTS.iter().enumerate() {
            let active = self.selected / SIZE == i;
            let tab = area(i as f32 * 189., 60., 180., 38.);
            let response = keyed_button(ui, tab, title, active.then_some(MINT), *title);
            response
                .widget_info(|| WidgetInfo::selected(Role::RadioButton, !loading, active, *title));
            if !loading && response.clicked() {
                self.selected = i * SIZE + self.selected % SIZE;
            }
        }
        for (i, (offset, title)) in ROWS.iter().enumerate() {
            let row = self.selected / SIZE * SIZE + offset;
            let r = area(0., 110. + i as f32 * 59., 369., 52.);
            let cards = parse_board(&index.items[row].board).expect("checked cash board");
            let street = ["Flop", "Turn", "River"][cards.len() - 3];
            let active = self.selected == row;
            let response = hit(ui, r, ("cash board", i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    !loading,
                    active,
                    format!("{street} · {title} · {}", card_names(&cards)),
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
            heading(ui, r.left_center() + vec2(185., 0.), title, 15., TEXT);
            right(
                ui,
                r.right_center() - vec2(13., 0.),
                street,
                13.,
                if active { MINT } else { MUTED },
            );
            if !loading && response.clicked() {
                self.selected = row;
            }
        }
        if previous != self.selected {
            self.error = None;
            ui.ctx().request_discard("Select a cash study");
        }
        let item = &index.items[self.selected];
        details(ui, area(402., 60., 488., 400.), item);
        ui.painter()
            .hline(r.x_range(), p.y + 475., Stroke::new(1., LINE));
        if !(live || busy || loading) {
            let start = button_response(ui, area(0., 486., 208., 42.), PRACTICE, Some(GOLD));
            start.widget_info(|| WidgetInfo::labeled(Role::Button, true, PRACTICE));
            let focus = self.focus_practice.take();
            let (hint, width) = if item.id == river::ITEM {
                let compare =
                    button_response(ui, area(402., 486., 268., 42.), river::ENTRY, Some(MINT));
                compare.widget_info(|| WidgetInfo::labeled(Role::Button, true, river::ENTRY));
                if focus == Some(river::ENTRY) {
                    compare.request_focus();
                } else if compare.clicked() && !practice::repeating(ui) {
                    self.start(ui, index, Task::Compare);
                    return;
                }
                ("Four flops", 160.)
            } else {
                ("Try four flops without changing your Study.", 440.)
            };
            let pick = button_response(ui, area(688., 486., 202., 42.), flop::ENTRY, Some(BLUE));
            pick.widget_info(|| WidgetInfo::labeled(Role::Button, true, flop::ENTRY));
            if std::mem::take(&mut self.focus_picker) {
                pick.request_focus();
            } else if pick.clicked() && !practice::repeating(ui) {
                self.picker = Some(flop::Picker::new());
                self.error = None;
                ui.ctx().request_discard("Choose a cash flop");
                return;
            }
            label(ui, p + vec2(230., 507.), hint, 16., TEXT);
            readout(ui, area(228., 486., width, 42.), "practice scope", || {
                hint.into()
            });
            if focus == Some(PRACTICE) {
                start.request_focus();
            } else if start.clicked() && !practice::repeating(ui) {
                self.start(ui, index, Task::Practice);
                return;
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
        {
            self.start(ui, index, Task::Open);
        }
    }
}

fn details(ui: &Ui, r: Rect, item: &Item) {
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
        format!("{chips}. {seats} {line} {bets} {gap}. {rounds}. {note}")
    });
}
