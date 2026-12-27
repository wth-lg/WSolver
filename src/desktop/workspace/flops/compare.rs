//! A comparison owns the current decision until Edit picks returns to the catalog.
mod groups;
mod table;

use super::{Data, details, list::percent};
use crate::desktop::{model::Setup, paint::*};
use chop_solver::cards::card_name;
use eframe::egui::*;
use groups::Results;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};
use wsolver::{
    navigation::{Kind, Next, Tree},
    reports::flops::strategy::{self, Report},
};

const SEAT: [&str; 2] = ["OOP", "IP"];
const SECONDS: u32 = 60;

pub(super) struct View {
    lines: Vec<Line>,
    decision: usize,
    job: Option<Job>,
    result: Option<Result<Results, String>>,
}

struct Job {
    current: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Report, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Job {
    fn start(ctx: &Context, data: &Data, picks: &[usize], decision: usize) -> Result<Self, String> {
        let tree = data.tree.clone();
        let boards: Vec<_> = picks
            .iter()
            .map(|&i| data.catalog.boards[i].cards)
            .collect();
        let (tx, rx) = mpsc::sync_channel(1);
        let current = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let job = Self {
            current: current.clone(),
            stop: stop.clone(),
            rx,
        };
        let ctx = ctx.clone();
        thread::Builder::new()
            .spawn(move || {
                let line: Vec<_> = tree.decisions()[decision]
                    .line
                    .iter()
                    .map(String::as_str)
                    .collect();
                let answer =
                    strategy::compare(tree.spot(), &boards, &line, SECONDS.into(), |step| {
                        if stop.load(Ordering::Relaxed) {
                            return false;
                        }
                        current.store(step.completed + 1, Ordering::Relaxed);
                        ctx.request_repaint();
                        true
                    });
                let _ = tx.send(answer);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(job)
    }

    fn poll(&self, ctx: &Context, data: &Data, picks: &[usize]) -> Option<Result<Report, String>> {
        match self.rx.try_recv() {
            Ok(value) => return Some(value),
            Err(TryRecvError::Disconnected) => {
                return Some(Err(
                    "Comparison stopped unexpectedly. Try a smaller selection.".into(),
                ));
            }
            Err(TryRecvError::Empty) => {}
        }
        let frame = Frame::new().fill(PANEL).corner_radius(16).inner_margin(24);
        Modal::new(Id::unique("compare progress"))
            .frame(frame)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(410., 154.));
                let n = self.current.load(Ordering::Relaxed);
                let total = picks.len();
                let title = if n == 0 {
                    "Preparing flops…".to_string()
                } else {
                    let flop = &data.catalog.boards[picks[n - 1]];
                    for (i, &c) in flop.cards.iter().enumerate() {
                        let x = r.right() - 102. + i as f32 * 35.;
                        card(ui, rect(x, r.top(), 30., 44.), c);
                    }
                    format!("Solving flop {n} of {total}")
                };
                heading(ui, r.min + vec2(0., 22.), title, 21., TEXT);
                let bar = rect(r.left(), r.top() + 62., r.width(), 5.);
                ui.painter().rect_filled(bar, 3, WELL);
                let done = n.saturating_sub(1) as f32 / total as f32;
                ui.painter()
                    .rect_filled(bar.with_max_x(bar.left() + bar.width() * done), 3, MINT);
                let hint = "Stopping lets the current solve finish first.";
                label(ui, r.min + vec2(0., 90.), hint, 14., MUTED);
                let stop = rect(r.left(), r.bottom() - 36., 170., 36.);
                if self.stop.load(Ordering::Relaxed) {
                    heading(ui, r.min + vec2(0., 134.), "Stopping…", 16., GOLD);
                } else if button(ui, stop, "Stop after board", None) {
                    self.stop.store(true, Ordering::Relaxed);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(80));
        None
    }
}

#[derive(Default, Clone)]
struct Line {
    title: String,
    actions: Vec<(String, Color32)>,
}

// Display labels follow native node and column order. Only exact tree keys go to the solver.
impl View {
    pub fn new(tree: &Tree) -> Self {
        let mut lines = vec![Line::default(); tree.decisions().len()];
        let mut paid = vec![[0.; 2]; lines.len()];
        lines[0].title = "Flop start".into();
        for d in tree.decisions() {
            for c in &d.choices {
                let mut a = c.action;
                // Like Study, show the chips still owed on a call. Native amounts are street totals.
                if a.kind == Kind::Call {
                    a.amount -= paid[d.index][d.player];
                }
                let (name, color) = action(&a, c.column);
                if let Next::Decision(next) = c.next {
                    paid[next] = paid[d.index];
                    paid[next][d.player] = a.amount;
                    let step = format!("{} {name}", SEAT[d.player]);
                    lines[next].title = if d.index == 0 {
                        step
                    } else {
                        format!("{}  ›  {step}", lines[d.index].title)
                    };
                }
                lines[d.index].actions.push((name, color));
            }
        }
        Self {
            lines,
            decision: 0,
            job: None,
            result: None,
        }
    }
}

fn decision(ui: &Ui, r: Rect, v: &mut View) {
    let b = hit(ui, r, "comparison line");
    ui.painter().rect_filled(r, 8, WELL);
    let hot = b.hovered() || b.has_focus();
    outline(ui, r, 8, if hot { MINT } else { LINE });
    let frame = Frame::popup(ui.style()).fill(PANEL).inner_margin(8);
    Popup::menu(&b).frame(frame).show(|ui| {
        ui.set_width(r.width());
        ScrollArea::vertical().max_height(310.).show(ui, |ui| {
            for (i, line) in v.lines.iter().enumerate() {
                let selected = i == v.decision;
                let color = if selected { MINT } else { TEXT };
                let text = RichText::new(&line.title).size(15.).color(color);
                let option = Button::selectable(selected, text)
                    .wrap()
                    .min_size(vec2(r.width(), 34.));
                if ui.add(option).clicked() {
                    if !selected {
                        v.decision = i;
                        v.result = None;
                    }
                    ui.close();
                }
            }
        });
    });
    let line = r.shrink2(vec2(12., 0.)).with_max_x(r.right() - 32.);
    table::fit(ui, line, &v.lines[v.decision].title, 16., TEXT);
    let p = r.right_center() - vec2(18., 0.);
    ui.painter()
        .line_segment([p - vec2(4., 2.), p + vec2(0., 2.)], Stroke::new(2., MINT));
    ui.painter()
        .line_segment([p + vec2(0., 2.), p + vec2(4., -2.)], Stroke::new(2., MINT));
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    data: &Data,
    picks: &[usize],
    busy: bool,
    view: &mut Option<View>,
) -> Option<Setup> {
    let v = view.as_mut()?;
    if let Some(job) = &v.job {
        if let Some(result) = job.poll(ui.ctx(), data, picks) {
            v.result = Some(result.map(Results::new));
            v.job = None;
        } else {
            ui.disable();
        }
    }
    let p = r.min + vec2(10., 30.);
    heading(ui, p, "Compare flops", 27., TEXT);
    let target = data.tree.spot().target_exploitability;
    let target = if target >= 1e6 {
        format!("{target:e}")
    } else {
        crate::desktop::model::chips(target)
    };
    let source = if data.copied {
        "Study snapshot"
    } else {
        "Shove example"
    };
    let limits = format!(
        "{source}   ·   {} selected   ·   Target {target}% pot   ·   {} s per flop   ·   {SECONDS} s total",
        picks.len(),
        data.setup.limits.max_seconds
    );
    label(ui, p + vec2(0., 29.), limits, 14., MUTED);
    let end = r.right() - 10.;
    details(ui, rect(end - 362., p.y - 4., 72., 26.), data);
    let edit = rect(end - 278., p.y - 10., 108., 38.);
    if button(ui, edit, "Edit picks", None) {
        *view = None;
        ui.ctx().request_discard("Edit selected flops");
        return None;
    }
    if picks.is_empty() {
        panel(ui, r.with_min_y(p.y + 50.));
        heading(ui, p + vec2(18., 94.), "No flops selected", 22., TEXT);
        let hint = "Choose Edit picks and pick one or more boards to compare.";
        label(ui, p + vec2(18., 127.), hint, 16., MUTED);
        return None;
    }

    let top = rect(r.left(), p.y + 50., r.width(), 120.);
    panel(ui, top);
    let q = top.min + vec2(16., 29.);
    heading(ui, q, "Decision", 15., MUTED);
    let selector = rect(q.x + 80., q.y - 18., top.width() - 314., 36.);
    decision(ui, selector, v);
    let node = &data.tree.decisions()[v.decision];
    let actor = ["Out of position", "In position"][node.player];
    let seat = pos2(top.right() - 185., q.y);
    heading(ui, seat, format!("{actor} to act"), 17., MINT);
    let run = rect(end - 158., p.y - 10., 158., 38.);
    if busy {
        label(ui, run.left_center(), "Study is busy", 15., GOLD);
    } else if v.job.is_none() && button(ui, run, "Run comparison", Some(MINT)) {
        v.result = None;
        match Job::start(ui.ctx(), data, picks, v.decision) {
            Ok(job) => v.job = Some(job),
            Err(e) => v.result = Some(Err(e)),
        }
        ui.ctx().request_discard("Start comparison");
    }
    let report = v
        .result
        .as_ref()
        .and_then(|res| res.as_ref().ok())
        .map(|s| &s.report);
    let selected = report.map_or_else(
        || {
            picks
                .iter()
                .map(|&i| data.catalog.boards[i].probability)
                .sum()
        },
        |s| s.selected_mass,
    );
    let masses = [
        ("Selected chance", Some(selected)),
        ("Complete chance", report.map(|s| s.covered_mass)),
        ("Reached weight", report.map(|s| s.reached_mass)),
    ];
    for (i, (name, value)) in masses.into_iter().enumerate() {
        let at = q + vec2((top.width() - 32.) * i as f32 / 3., 41.);
        label(ui, at, name, 14., MUTED);
        let text = value.map_or_else(|| "—".into(), percent);
        heading(ui, at + vec2(128., 0.), text, 17., TEXT);
    }
    let note = "Weight = flop chance × reach at this decision. Only complete flops count toward the mix and EV from flop start.";
    label(ui, q + vec2(0., 69.), note, 14., MUTED);
    let body = r.with_min_y(top.bottom() + 12.);
    let results = match &mut v.result {
        Some(Err(error)) => {
            panel(ui, body);
            paragraph(ui, body.shrink(22.), error, CORAL);
            return None;
        }
        Some(Ok(s)) => {
            s.tabs(ui, p + vec2(212., 0.));
            Some(s)
        }
        None => None,
    };
    let cards = table::show(ui, body, data, picks, &v.lines[v.decision], results, busy)?;
    let mut setup = data.setup.clone();
    setup.board = cards.map(card_name).join(" ");
    setup.line = node.line.clone();
    Some(setup)
}
