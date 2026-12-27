//! Each picker owns its result channel. Dismissing it cancels the next card.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use wsolver::reports::{self, Options, Progress, Report, Row, Status};

pub(super) struct Explorer {
    state: State,
    selected: Option<Card>,
    sort: Sort,
}

enum State {
    Running(Job),
    Ready(Report),
    Failed(String),
}

struct Job {
    cancel: Arc<AtomicBool>,
    updates: Receiver<Update>,
    progress: Option<Progress>,
}

enum Update {
    Card(Progress),
    Done(Result<Report, String>),
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Explorer {
    pub(super) fn start(
        ctx: &Context,
        study: &Study,
        picker: &Picker,
        worker: &mut Option<JoinHandle<()>>,
        limits: &mut crate::desktop::limits::Panel,
    ) -> Self {
        let parent = study.solved.clone();
        let line = picker.line.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        let (tx, updates) = mpsc::channel();
        let ctx = ctx.clone();
        let estimate = limits.take_job();
        let task = std::thread::Builder::new().spawn(move || {
            if let Some(job) = estimate {
                let _ = job.recv();
            }
            let options = Options {
                threads: parent.tree().spot().threads,
                max_seconds: 15.,
                strategy: None,
            };
            // At most one progress event per legal card and one final report.
            let result = reports::runouts(&parent, &line, options, |p| {
                !stopped.load(Ordering::Relaxed) && tx.send(Update::Card(p)).is_ok()
            });
            let _ = tx.send(Update::Done(result));
            ctx.request_repaint();
        });
        let state = match task {
            Ok(handle) => {
                *worker = Some(handle);
                State::Running(Job {
                    cancel,
                    updates,
                    progress: None,
                })
            }
            Err(e) => State::Failed(format!("Could not start the report. {e}")),
        };
        Self {
            state,
            selected: picker.selected,
            sort: Sort::Deck,
        }
    }

    fn poll(&mut self) {
        let State::Running(job) = &mut self.state else {
            return;
        };
        let result = loop {
            match job.updates.try_recv() {
                Ok(Update::Card(p)) => job.progress = Some(p),
                Ok(Update::Done(result)) => break result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err("Report worker stopped unexpectedly.".into());
                }
            }
        };
        self.state = match result {
            Ok(mut report) => {
                self.sort.apply(&mut report.rows);
                if !report
                    .rows
                    .iter()
                    .any(|row| Some(row.card) == self.selected)
                {
                    self.selected = report.rows.first().map(|row| row.card);
                }
                State::Ready(report)
            }
            Err(e) => State::Failed(e),
        };
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        trail: &str,
        amounts: &str,
    ) -> Option<Action> {
        self.poll();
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
        right(ui, pos2(r.right(), y + 15.), amounts, 15., TEXT);
        right(
            ui,
            pos2(r.right(), y + 48.),
            "Range weights and blockers change each card’s chance.",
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
            State::Running(job) => {
                let (status, fraction) =
                    job.progress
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
                    "Stopping keeps completed cards after the current one.",
                    14.,
                    MUTED,
                );
                if job.cancel.load(Ordering::Relaxed) {
                    label(
                        ui,
                        pos2(x, r.bottom() - 19.),
                        "Stopping after this card…",
                        14.,
                        GOLD,
                    );
                } else if button(ui, footer(305., 145.), "Stop report", None) {
                    job.cancel.store(true, Ordering::Relaxed);
                }
                if button(ui, footer(150., 150.), "Back to Study", None) {
                    return Some(Action::Cancel);
                }
                return None;
            }
            State::Failed(message) => {
                heading(ui, pos2(x, y + 118.), "Report unavailable", 20., CORAL);
                paragraph(ui, r.with_min_y(y + 148.), message, TEXT);
            }
            State::Ready(report) => {
                table(
                    ui,
                    rect(x, y + 83., 495., 415.),
                    &mut report.rows,
                    &mut self.selected,
                    &mut self.sort,
                );
                let top = rect(x + 515., y + 83., 401., 171.);
                let equity = report.equity.as_ref();
                block(ui, top, "Weighted average", equity.map(|v| v.mean));
                let coverage = equity.map_or(0., |v| v.coverage);
                label(
                    ui,
                    top.min + vec2(16., 104.),
                    format!("Equity covers {} of deals", reach(coverage)),
                    14.,
                    MUTED,
                );
                paragraph(
                    ui,
                    top.shrink(16.).with_min_y(top.top() + 128.),
                    "Showdown equity assumes no more betting.",
                    MUTED,
                );
                if let Some(row) = report
                    .rows
                    .iter()
                    .find(|row| Some(row.card) == self.selected)
                {
                    let lower = rect(x + 515., y + 268., 401., 237.);
                    let name = card_name(row.card);
                    block(
                        ui,
                        lower,
                        &format!("{name}   ·   {:.3}% chance", row.probability * 100.),
                        row.showdown.as_ref().map(|v| v.equity),
                    );
                    if let Some(s) = &row.showdown {
                        label(
                            ui,
                            lower.min + vec2(16., 104.),
                            format!("Live combos     OOP {}     IP {}", s.hands[0], s.hands[1]),
                            14.,
                            MUTED,
                        );
                    }
                    let text = match &row.status {
                        Status::Failed(e) => e.as_str(),
                        Status::TimeLimit => "Time limit reached.",
                        Status::Cancelled => "Cancelled before this card.",
                        _ => {
                            "Select a card in the list to compare it with the average. Choose it to return to the deck and solve."
                        }
                    };
                    paragraph(
                        ui,
                        lower.shrink(16.).with_min_y(lower.top() + 134.),
                        text,
                        TEXT,
                    );
                    if button(
                        ui,
                        footer(140., 140.),
                        &format!("Choose {name}"),
                        Some(MINT),
                    ) {
                        return Some(Action::Deck(Some(row.card)));
                    }
                }
                label(
                    ui,
                    pos2(x, r.bottom() - 19.),
                    "Chance is conditional on the betting line above.",
                    14.,
                    MUTED,
                );
            }
        }
        button(ui, footer(276., 126.), "Back to deck", None).then_some(Action::Deck(None))
    }
}

fn block(ui: &Ui, r: Rect, title: &str, equity: Option<[f64; 2]>) {
    ui.painter().rect_filled(r, 12, WELL);
    let p = r.min + vec2(16., 24.);
    heading(ui, p, title, 18., TEXT);
    if let Some([oop, ip]) = equity {
        heading(
            ui,
            p + vec2(0., 34.),
            format!("OOP {:.2}%", 100. * oop),
            16.,
            MINT,
        );
        right(
            ui,
            pos2(r.right() - 16., p.y + 34.),
            format!("IP {:.2}%", 100. * ip),
            16.,
            GOLD,
        );
        split(ui, rect(p.x, p.y + 51., r.width() - 32., 7.), oop);
    } else {
        label(
            ui,
            p + vec2(0., 34.),
            "Showdown equity unavailable",
            14.,
            MUTED,
        );
    }
}

fn split(ui: &Ui, r: Rect, oop: f64) {
    let mid = r.left() + r.width() * oop as f32;
    ui.painter().rect_filled(r.with_max_x(mid), 2, MINT);
    ui.painter().rect_filled(r.with_min_x(mid), 2, GOLD);
}

#[derive(PartialEq, Eq, Clone, Copy, Hash, Debug)]
enum Sort {
    Deck,
    Oop,
    Ip,
}
impl Sort {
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

fn table(ui: &mut Ui, r: Rect, rows: &mut [Row], selected: &mut Option<Card>, sort: &mut Sort) {
    let x = r.left();
    let y = r.top();
    heading(
        ui,
        pos2(x, y + 16.),
        format!("{} legal cards", rows.len()),
        17.,
        TEXT,
    );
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
            rect(x + 188. + i as f32 * 102., y, 94., 32.),
            name,
            (*sort == by).then_some(MINT),
        ) {
            *sort = by;
            by.apply(rows);
            *selected = rows.first().map(|v| v.card);
        }
    }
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
    ScrollArea::vertical().show_rows(&mut child, 34., rows.len(), |ui, range| {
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
            right(
                ui,
                p + vec2(134., 0.),
                format!("{:.3}%", 100. * row.probability),
                14.,
                TEXT,
            );
            if let Some(s) = &row.showdown {
                right(
                    ui,
                    p + vec2(208., 0.),
                    format!("{:.2}%", s.equity[0] * 100.),
                    14.,
                    MINT,
                );
                split(ui, rect(p.x + 220., p.y - 3., 73., 6.), s.equity[0]);
                right(
                    ui,
                    p + vec2(357., 0.),
                    format!("{:.2}%", s.equity[1] * 100.),
                    14.,
                    GOLD,
                );
            }
            let (state, col) = match row.status {
                Status::Cancelled => ("Cancelled", MUTED),
                Status::TimeLimit => ("Time limit", GOLD),
                Status::Failed(_) => ("Failed", CORAL),
                _ => ("Equity", MUTED),
            };
            label(ui, p + vec2(385., 0.), state, 13., col);
        }
    });
}
