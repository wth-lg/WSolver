//! Each picker owns its result channel. Dismissing it cancels the next card.
pub(super) mod chart;
use super::*;
use crate::desktop::model::Limits;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use wsolver::reports::{self, Budget, Options, Progress, Report, Row, Status};

pub(super) const REPORT_SECONDS: f64 = 15.;
const QUICK_ITERATIONS: u32 = 20;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Equity,
    Quick,
    Strategy,
}

// A card may finish after the cooperative deadline. Never raise Study's
// memory, iteration or per-solve time limit for a report.
pub(super) fn budget(study: &Study) -> Budget<'static> {
    let spot = study.solved.tree().spot();
    Budget {
        max_iterations: spot.max_iterations.min(2000),
        max_seconds: spot.max_seconds.unwrap_or(REPORT_SECONDS).min(2.),
        target_pct: spot.target_exploitability,
        max_memory_mb: spot.max_memory_mb,
        cards: None,
    }
}

fn native_budget(study: &Study) -> Budget<'static> {
    let mut card = budget(study);
    card.max_memory_mb = card.max_memory_mb.min(Limits::STANDARD_MIB as usize);
    card
}

pub(super) struct Explorer {
    mode: Mode,
    state: State<Report>,
    pub(super) selected: Option<Card>,
    sort: Sort,
    comparison: chart::Comparison,
}

pub(super) enum State<T> {
    Running(Job<T>),
    Ready(T),
    Failed(String),
}

pub(super) struct Job<T> {
    cancel: Arc<AtomicBool>,
    updates: Receiver<Update<T>>,
    progress: Option<Progress>,
}

enum Update<T> {
    Card(Progress),
    Done(Result<T, String>),
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> State<T> {
    pub(super) fn start(
        ctx: &Context,
        worker: &mut Option<JoinHandle<()>>,
        limits: &mut crate::desktop::limits::Panel,
        run: impl FnOnce(&AtomicBool, &mut dyn FnMut(Progress) -> bool) -> Result<T, String>
        + Send
        + 'static,
    ) -> Self {
        let ctx = ctx.clone();
        let estimate = limits.take_job();
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        let (tx, updates) = mpsc::channel();
        let task = std::thread::Builder::new().spawn(move || {
            if let Some(job) = estimate {
                let _ = job.recv();
            }
            // At most one progress event per legal card and one final report.
            let result = run(&stopped, &mut |p| {
                !stopped.load(Ordering::Relaxed) && tx.send(Update::Card(p)).is_ok()
            });
            let _ = tx.send(Update::Done(result));
            ctx.request_repaint();
        });
        match task {
            Ok(handle) => {
                *worker = Some(handle);
                State::Running(Job {
                    cancel,
                    updates,
                    progress: None,
                })
            }
            Err(e) => State::Failed(format!("Could not start the report. {e}")),
        }
    }

    pub(super) fn poll(&mut self) -> bool {
        let State::Running(job) = self else {
            return false;
        };
        let result = loop {
            match job.updates.try_recv() {
                Ok(Update::Card(p)) => job.progress = Some(p),
                Ok(Update::Done(result)) => break result,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    break Err("Report worker stopped unexpectedly.".into());
                }
            }
        };
        *self = match result {
            Ok(report) => State::Ready(report),
            Err(e) => State::Failed(e),
        };
        true
    }
}
impl<T> Job<T> {
    pub(super) fn show(&self, ui: &Ui, r: Rect) -> Option<Action> {
        let x = r.left();
        let footer = |offset, w| rect(r.right() - offset, r.bottom() - 38., w, 38.);
        let (status, fraction) =
            self.progress
                .map_or(("Preparing legal cards…".into(), 0.), |p| {
                    (
                        format!(
                            "{} of {} complete    ·    Calculating {}",
                            p.completed,
                            p.total,
                            card_name(p.card)
                        ),
                        p.completed as f32 / p.total as f32,
                    )
                });
        let center = r.center();
        heading(ui, center - vec2(200., 40.), status, 18., TEXT);
        let track = rect(center.x - 200., center.y - 8., 400., 8.);
        ui.painter().rect_filled(track, 4, LINE);
        ui.painter()
            .rect_filled(track.with_max_x(track.left() + 400. * fraction), 4, MINT);
        label(
            ui,
            center + vec2(-200., 28.),
            "Stop to keep the cards already measured.",
            14.,
            MUTED,
        );
        label(
            ui,
            center + vec2(-200., 52.),
            "Back to Study cancels and discards this report.",
            14.,
            MUTED,
        );
        if self.cancel.load(Ordering::Relaxed) {
            label(ui, pos2(x, r.bottom() - 19.), "Stopping report…", 14., GOLD);
        } else if button(ui, footer(305., 145.), "Stop report", None) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        if button(ui, footer(150., 150.), "Back to Study", None) {
            return Some(Action::Cancel);
        }

        None
    }
}

impl Explorer {
    pub(super) fn start(
        ctx: &Context,
        study: &Study,
        picker: &Picker,
        mode: Mode,
        worker: &mut Option<JoinHandle<()>>,
        limits: &mut crate::desktop::limits::Panel,
    ) -> Self {
        let mut card = native_budget(study);
        if mode == Mode::Quick {
            card.max_iterations = card.max_iterations.min(QUICK_ITERATIONS);
        }
        let options = Options {
            threads: study.solved.tree().spot().threads,
            max_seconds: REPORT_SECONDS,
            strategy: (mode != Mode::Equity).then_some(card),
        };
        let parent = study.solved.clone();
        let line = picker.line.clone();
        let state = State::start(ctx, worker, limits, move |_, proceed| {
            reports::runouts(&parent, &line, options, proceed)
        });
        let prior = picker.explorer.as_ref();
        Self {
            state,
            mode,
            selected: prior.and_then(|e| e.selected).or(picker.selected),
            sort: prior.map_or(Sort::Deck, |e| e.sort),
            comparison: prior.map(|e| e.comparison).unwrap_or_default(),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        trail: &str,
        amounts: &str,
    ) -> Option<Action> {
        let arrived = self.state.poll();
        let x = r.left();
        let y = r.top();
        let title = if study.board.len() == 3 {
            "Turn report"
        } else {
            "River report"
        };
        heading(ui, pos2(x, y + 15.), title, 24., TEXT);
        ui.painter().text(
            pos2(x, y + 48.),
            Align2::LEFT_CENTER,
            trail,
            fit(ui, trail, 15., 455.),
            MINT,
        );
        ui.painter().text(
            pos2(r.right(), y + 15.),
            Align2::RIGHT_CENTER,
            amounts,
            fit(ui, amounts, 15., 278.),
            TEXT,
        );
        let label_mode = match self.mode {
            Mode::Quick => "Quick pass",
            Mode::Strategy => "Fresh solves",
            Mode::Equity => "Showdown equity",
        };
        if matches!(self.state, State::Ready(_)) && self.comparison.open {
            if button(
                ui,
                rect(x + 336., y - 1., 143., 32.),
                "Decision report",
                None,
            ) {
                return Some(Action::Decision);
            }
        } else {
            heading(ui, pos2(x + 340., y + 15.), label_mode, 15., MINT);
        }
        right(
            ui,
            pos2(r.right(), y + 48.),
            if self.comparison.open && self.mode == Mode::Equity {
                "Parent target met · Equity assumes no further bets."
            } else if self.comparison.open && self.mode == Mode::Quick {
                "Quick pass · Native root solves · Parent target met"
            } else if self.comparison.open {
                "Fresh solves · Native roots · Parent target met"
            } else if self.mode == Mode::Equity {
                "Range weights and blockers change each card’s chance."
            } else {
                "Fresh solves may play differently from the original strategy."
            },
            14.,
            MUTED,
        );
        for (i, &c) in study.board.iter().enumerate() {
            card(ui, rect(x + 180. + 34. * i as f32, y, 29., 37.), c);
        }
        ui.painter()
            .hline(r.x_range(), y + 69., Stroke::new(1., LINE));
        let footer = |offset, w| rect(r.right() - offset, r.bottom() - 38., w, 38.);
        match &mut self.state {
            State::Running(job) => return job.show(ui, r),
            State::Failed(message) => {
                heading(ui, pos2(x, y + 118.), "Report unavailable", 20., CORAL);
                paragraph(ui, r.with_min_y(y + 148.), message, TEXT);
            }
            State::Ready(report) => {
                if arrived {
                    self.sort.apply(&mut report.rows);
                    if !report
                        .rows
                        .iter()
                        .any(|row| Some(row.card) == self.selected)
                    {
                        self.selected = report.rows.first().map(|row| row.card);
                    }
                }
                let toggle = if self.comparison.open {
                    "Table"
                } else {
                    "Compare cards"
                };
                let switched = button(ui, rect(x + 490., y - 1., 136., 32.), toggle, None);
                if switched {
                    self.comparison.open = !self.comparison.open;
                }
                let top = rect(x + 515., y + 83., 401., 205.);
                if self.comparison.open {
                    self.comparison.show(
                        ui,
                        r,
                        report,
                        &mut self.selected,
                        &mut self.sort,
                        self.mode,
                    );
                } else {
                    table(
                        ui,
                        rect(x, y + 83., 495., 415.),
                        &mut report.rows,
                        &mut self.selected,
                        &mut self.sort,
                        arrived || switched,
                    );
                    results::average(ui, top, report, self.mode != Mode::Equity);
                }
                if let Some(row) = report
                    .rows
                    .iter()
                    .find(|row| Some(row.card) == self.selected)
                {
                    let name = card_name(row.card);
                    if !self.comparison.open {
                        results::detail(ui, top.translate(vec2(0., 217.)), row);
                    }
                    if button(
                        ui,
                        footer(140., 140.),
                        &format!("Choose {name}"),
                        Some(MINT),
                    ) {
                        return Some(Action::Deck(Some(row.card)));
                    }
                }
                if let Some(action) = controls(ui, r, study) {
                    return Some(action);
                }
            }
        }
        button(ui, footer(276., 126.), "Back to deck", None).then_some(Action::Deck(None))
    }
}

fn controls(ui: &Ui, r: Rect, study: &Study) -> Option<Action> {
    let full = native_budget(study);
    let start = pos2(r.left(), r.bottom() - 38.);
    if QUICK_ITERATIONS < full.max_iterations
        && button(
            ui,
            Rect::from_min_size(start, vec2(116., 38.)),
            "Quick pass",
            None,
        )
    {
        return Some(Action::Explore(Mode::Quick));
    }
    if button(
        ui,
        Rect::from_min_size(start + vec2(125., 0.), vec2(125., 38.)),
        "Solve all",
        None,
    ) {
        return Some(Action::Explore(Mode::Strategy));
    }
    let iters = if QUICK_ITERATIONS < full.max_iterations {
        format!("Quick {} · All {}", QUICK_ITERATIONS, full.max_iterations)
    } else {
        format!("All {}", full.max_iterations)
    };
    let info = format!(
        "{iters} iter/card   ·   Target {}% pot",
        chips(full.target_pct)
    );
    let caps = format!(
        "{} s/card   ·   {REPORT_SECONDS} s total   ·   {} MiB/card",
        full.max_seconds, full.max_memory_mb
    );
    ui.painter().text(
        start + vec2(264., 9.),
        Align2::LEFT_CENTER,
        &info,
        fit(ui, &info, 13., 362.),
        TEXT,
    );
    label(ui, start + vec2(264., 30.), caps, 13., MUTED);

    let hints = Rect::from_min_size(start + vec2(264., 0.), vec2(362., 38.));
    ui.interact(hints,ui.make_persistent_id("report limits"),Sense::hover()).on_hover_text(
        "Both runs attempt all legal cards. Time limits can overrun while a card finishes. MiB limits estimated solver tables and tree per card."
    );
    None
}

#[derive(PartialEq, Eq, Clone, Copy, Hash, Debug)]
enum Sort {
    Deck,
    Oop,
    Ip,
}
impl Sort {
    fn controls(&mut self, ui: &Ui, at: Pos2, rows: &mut [Row]) -> bool {
        for (i, (name, by)) in [
            ("Deck", Sort::Deck),
            ("Best OOP", Sort::Oop),
            ("Best IP", Sort::Ip),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                rect(at.x + i as f32 * 102., at.y, 94., 32.),
                name,
                (*self == by).then_some(MINT),
            ) {
                *self = by;
                by.apply(rows);
                return true;
            }
        }
        false
    }

    fn apply(self, rows: &mut [Row]) {
        rows.sort_by_key(|row| std::cmp::Reverse(row.card));
        if self != Self::Deck {
            let score = |row: &Row| {
                row.showdown
                    .as_ref()
                    .map_or(-1., |s| s.equity[usize::from(self == Self::Ip)])
            };
            rows.sort_by(|a, b| score(b).total_cmp(&score(a)));
        }
    }
}

fn table(
    ui: &mut Ui,
    r: Rect,
    rows: &mut [Row],
    selected: &mut Option<Card>,
    sort: &mut Sort,
    reveal: bool,
) {
    let x = r.left();
    let y = r.top();
    heading(
        ui,
        pos2(x, y + 16.),
        format!("{} legal cards", rows.len()),
        17.,
        TEXT,
    );
    let sorted = sort.controls(ui, pos2(x + 188., y), rows);
    for (dx, name) in [
        (10., "Card"),
        (83., "Chance"),
        (171., "OOP"),
        (325., "IP"),
        (385., "Status"),
    ] {
        heading(ui, pos2(x + dx, y + 56.), name, 13., MUTED);
    }
    let body = r.with_min_y(y + 74.);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(body)
            .id_salt(("runout cards", *sort)),
    );
    child.shrink_clip_rect(body);
    let mut scroll = ScrollArea::vertical();
    if sorted {
        scroll = scroll.vertical_scroll_offset(0.);
    } else if reveal && let Some(index) = rows.iter().position(|row| Some(row.card) == *selected) {
        let step = 34. + child.spacing().item_spacing.y;
        scroll = scroll.vertical_scroll_offset(index as f32 * step);
    }
    scroll.show_rows(&mut child, 34., rows.len(), |ui, range| {
        for index in range {
            let row = &rows[index];
            let (_, tile) = ui.allocate_space(vec2(r.width() - 16., 34.));
            let pick = hit(ui, tile, ("runout", row.card));
            let name = card_name(row.card);
            pick.widget_info(|| {
                WidgetInfo::selected(Role::Button, true, *selected == Some(row.card), &name)
            });
            if pick.clicked() {
                *selected = Some(row.card);
            }
            if *selected == Some(row.card) || pick.hovered() || pick.has_focus() {
                ui.painter().rect_filled(
                    tile,
                    6,
                    if *selected == Some(row.card) {
                        rgb(33, 69, 74)
                    } else {
                        LINE
                    },
                );
            }
            let p = tile.left_center();
            card(ui, rect(p.x + 6., p.y - 14., 22., 27.), row.card);
            heading(ui, p + vec2(35., 0.), name, 14., TEXT);
            right(ui, p + vec2(134., 0.), results::chance(row), 14., TEXT);
            if let Some(s) = &row.showdown {
                right(
                    ui,
                    p + vec2(208., 0.),
                    format!("{:.2}%", s.equity[0] * 100.),
                    14.,
                    MINT,
                );
                results::split(ui, rect(p.x + 220., p.y - 3., 73., 6.), s.equity[0]);
                right(
                    ui,
                    p + vec2(357., 0.),
                    format!("{:.2}%", s.equity[1] * 100.),
                    14.,
                    GOLD,
                );
            }
            let (state, col) = status(&row.status);
            label(ui, p + vec2(385., 0.), state, 13., col);
        }
    });
}

fn status(status: &Status) -> (&'static str, Color32) {
    match status {
        Status::Cancelled => ("Cancelled", MUTED),
        Status::TimeLimit => ("Time limit", GOLD),
        Status::Failed(_) => ("Failed", CORAL),
        Status::Target { .. } => ("At target", MINT),
        Status::Unfinished { .. } => ("Missed", GOLD),
        Status::Masked | Status::EquityOnly => ("Equity", MUTED),
    }
}
