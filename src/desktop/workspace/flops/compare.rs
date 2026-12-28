//! Edit picks drops the whole batch. Changing decisions only changes the view.
mod changes;
mod groups;
mod inspect;
mod practice;
mod progress;
mod table;
mod update;

use super::{Data, details, list::percent, saved::Dialog};
use crate::desktop::store::reports::{Entry, Grouping, Header, INVALID};
use crate::desktop::{
    model::{Setup, chips, display_chips},
    paint::*,
};
pub(super) use changes::Changes;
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
    navigation::{Action, Kind, Next, Tree},
    reports::flops::strategy::{archive, drill},
};

const SEAT: [&str; 2] = ["OOP", "IP"];
const SECONDS: u32 = 60;

pub(super) struct View {
    pub(super) changes: Option<Box<Changes>>,
    focus_compare: bool,
    lines: Vec<Line>,
    decision: usize,
    job: Option<Job>,
    updating: Option<update::Job>,
    notice: Option<String>,
    result: Option<Result<Results, String>>,
    inspector: Option<inspect::Inspector>,
    return_to: Option<Id>,
}

struct Job {
    current: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<archive::Comparison, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Job {
    fn start(ctx: &Context, data: &Data, picks: &[usize]) -> Result<Self, String> {
        let tree = data.tree.clone();
        let engine = data.engine();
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
                let answer = archive::compare_all(
                    tree.spot(),
                    &boards,
                    engine,
                    SECONDS.into(),
                    archive::Limits::default(),
                    &stop,
                    |step| {
                        current.store(step.completed + 1, Ordering::Relaxed);
                        ctx.request_repaint();
                        true
                    },
                );
                let _ = tx.send(answer);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(job)
    }

    fn poll(
        &self,
        ctx: &Context,
        data: &Data,
        picks: &[usize],
    ) -> Option<Result<archive::Comparison, String>> {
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
                let (hint, stop_label) = if data.setup.limits.compact.is_some() {
                    ("Stop now to keep only finished flops.", "Stop comparison")
                } else {
                    (
                        "Stopping lets the current solve finish first.",
                        "Stop after board",
                    )
                };
                label(ui, r.min + vec2(0., 90.), hint, 14., MUTED);
                let stop = rect(r.left(), r.bottom() - 36., 170., 36.);
                if self.stop.load(Ordering::Relaxed) {
                    heading(ui, r.min + vec2(0., 134.), "Stopping…", 16., GOLD);
                } else if button(ui, stop, stop_label, None) {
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
    paid: [f32; 2],
    actor: String,
    receipt: String,
    actions: Vec<Move>,
}

#[derive(Clone)]
struct Move {
    name: String,
    color: Color32,
    payment: String,
}

// All native amounts include prior payments, even on a fold. Only smooth
// arithmetic roundoff when subtracting, never an explicit opening size.
fn payment(a: Action, paid: f32) -> String {
    if paid == 0. {
        chips(a.amount)
    } else {
        display_chips(a.amount - paid)
    }
}

fn move_name(a: Action, paid: f32) -> String {
    match a.kind {
        Kind::Raise => format!("Raise to {}", chips(a.amount)),
        Kind::AllIn if paid > 0. => format!("All-in to {}", chips(a.amount)),
        Kind::Call => format!("Call {}", payment(a, paid)),
        _ => action(&a, 0).0,
    }
}

// Display labels follow native node and column order. Only exact tree keys go to the solver.
impl View {
    pub(super) fn reopen(
        tree: &Tree,
        index: usize,
        comparison: archive::Comparison,
        entry: Entry,
        by: Grouping,
        focus: Option<usize>,
    ) -> Result<Self, String> {
        let mut v = Self::new(tree);
        let mut results = Results::new(comparison);
        results.by = by;
        results.regroup(index);
        if focus.is_some_and(|i| i >= results.groups.len()) {
            return Err(INVALID.into());
        }
        results.focus = focus;
        let name = entry.name.as_deref().ok_or(INVALID)?;
        results.marker = Some(format!("Reopened · {name}"));
        results.reopened = Some(entry);
        v.decision = index;
        v.focus_compare = true;
        v.result = Some(Ok(results));
        Ok(v)
    }

    pub(super) fn saved(&mut self, name: String) {
        if let Some(Ok(results)) = &mut self.result {
            results.marker = Some(format!("Saved · {name}"));
            results.reopened = None;
        }
    }

    pub fn new(tree: &Tree) -> Self {
        let mut lines = vec![Line::default(); tree.decisions().len()];
        lines[0].title = "Flop start".into();
        let spot = tree.spot();
        for d in tree.decisions() {
            let p = d.player;
            let paid = lines[d.index].paid;
            let seat = SEAT[p];
            let position = ["Out of position", "In position"][p];
            let pot = spot.pot + paid[0] + paid[1];
            let call = d.choices.iter().find(|c| c.action.kind == Kind::Call);
            let price = match call {
                Some(c) => {
                    let due = c.action.amount - paid[p];
                    format!(
                        "{} bb to call   ·   {} bb after calling",
                        payment(c.action, paid[p]),
                        display_chips(pot + due)
                    )
                }
                None => "Free check".into(),
            };
            lines[d.index].actor = format!("{position} to act  ·  {seat}");
            lines[d.index].receipt = format!(
                "{seat} paid {} bb   ·   {} bb behind   ·   Pot {} bb   ·   {price}",
                chips(paid[p]),
                display_chips(spot.stack - paid[p]),
                display_chips(pot)
            );
            for c in &d.choices {
                let name = move_name(c.action, paid[p]);
                if let Next::Decision(next) = c.next {
                    let title = if d.index == 0 {
                        format!("{seat} {name}")
                    } else {
                        format!("{}  ›  {seat} {name}", lines[d.index].title)
                    };
                    lines[next].title = title;
                    lines[next].paid = paid;
                    lines[next].paid[p] = c.action.amount;
                }
                lines[d.index].actions.push(Move {
                    name,
                    color: action(&c.action, c.column).1,
                    payment: format!("Pay {} bb now", payment(c.action, paid[p])),
                });
            }
        }
        Self {
            changes: None,
            focus_compare: false,
            lines,
            decision: 0,
            job: None,
            updating: None,
            notice: None,
            result: None,
            inspector: None,
            return_to: None,
        }
    }
}

fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.top_modal_layer().is_none())
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

fn decision(ui: &Ui, r: Rect, v: &mut View) {
    let b = hit(ui, r, "comparison line");
    b.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            b.enabled(),
            format!(
                "Decision · {} · {}",
                v.lines[v.decision].actor, v.lines[v.decision].title
            ),
        )
    });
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
                    v.decision = i;
                    ui.close();
                }
            }
        });
    });

    let n = v.lines.len();
    let x = r.right() + 8.;
    if button(ui, rect(x, r.top(), 68., 36.), "Prev", None) || shortcut(ui, Key::ArrowLeft) {
        v.decision = (v.decision + n - 1) % n;
    }
    if button(ui, rect(x + 76., r.top(), 68., 36.), "Next", None) || shortcut(ui, Key::ArrowRight) {
        v.decision = (v.decision + 1) % n;
    }
    let line = r.shrink2(vec2(12., 0.)).with_max_x(r.right() - 32.);
    table::fit(ui, line, &v.lines[v.decision].title, 16., TEXT);
    chevron(ui, r, true, MINT);
}

fn chevron(ui: &Ui, r: Rect, down: bool, color: Color32) {
    let p = r.right_center() - vec2(18., 0.);
    let dy = if down { 2. } else { -2. };
    for dx in [-4., 4.] {
        ui.painter().line_segment(
            [p + vec2(dx, -dy), p + vec2(0., dy)],
            Stroke::new(2., color),
        );
    }
}

fn solve_time(elapsed: f64) -> String {
    if elapsed < 1. {
        format!("{:.1} ms", elapsed * 1000.)
    } else {
        format!("{elapsed:.2} s")
    }
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    data: &Data,
    picks: &[usize],
    busy: bool,
    view: &mut Option<View>,
    dialog: &mut Option<Dialog>,
) -> Option<Setup> {
    let v = view.as_mut()?;
    if let Some(changes) = &mut v.changes {
        if changes.show(ui, r, &v.lines[v.decision]) {
            v.changes = None;
            ui.ctx().request_discard("Return to original report");
        }
        return None;
    }
    // Do not draw or register report controls while a question is visible.
    if let Some(Ok(results)) = &mut v.result
        && let Some(practice) = &mut results.practice
    {
        if !practice.show(
            ui,
            r,
            &results.set,
            v.decision,
            &v.lines[v.decision],
            &data.method,
        ) {
            results.practice = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Practice line")));
            ui.ctx().request_discard("Return to flop report");
        }
        return None;
    }
    v.poll_update(ui, data);
    if let Some(job) = &v.job {
        if let Some(result) = job.poll(ui.ctx(), data, picks) {
            v.result = Some(result.map(Results::new));
            v.job = None;
        } else {
            ui.disable();
        }
    }
    if let Some(inspector) = &mut v.inspector
        && let Some(Ok(results)) = &v.result
    {
        if let std::ops::ControlFlow::Break(next) = inspector.show(
            ui.ctx(),
            data,
            results,
            v.decision,
            &v.lines[v.decision],
            busy,
        ) {
            v.return_to = Some(inspector.origin);
            v.inspector = None;
            ui.ctx().request_discard("Return to selected flop");
            return next;
        }
        ui.disable();
    }
    let p = r.min + vec2(10., 30.);
    heading(ui, p, "Compare flops", 27., TEXT);
    let target = data.tree.spot().target_exploitability;
    let target = if target >= 1e6 {
        format!("{target:e}")
    } else {
        crate::desktop::model::chips(target)
    };
    let finished = v.result.as_ref().and_then(|res| res.as_ref().ok());
    let marker = finished.and_then(|s| s.marker.as_deref());
    let source = if let Some(name) = marker {
        name
    } else if data.copied {
        "Study snapshot"
    } else {
        "Shove example"
    };
    let limits = format!(
        "{source} · {} · {} selected · Target {target}% pot · {} s/flop · {SECONDS} s total",
        data.method,
        picks.len(),
        data.setup.limits.max_seconds
    );
    let end = r.right() - 10.;
    let subtitle = rect(p.x, p.y + 18., end - p.x - 315., 22.);
    table::fit(
        ui,
        subtitle,
        &limits,
        13.,
        if marker.is_some() { MINT } else { MUTED },
    );
    readout(ui, subtitle, "report status", || limits.clone());
    let complete = finished.is_some();
    let start = if complete { end - 402. } else { end - 362. };
    details(ui, rect(start, p.y - 4., 72., 26.), data);
    let edit = rect(start + 80., p.y - 10., 94., 38.);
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
    let previous = v.decision;
    let reopened = finished.and_then(|s| s.reopened.clone());
    let space = if reopened.is_some() { 198. } else { 0. };
    let selector = rect(q.x + 80., q.y - 18., top.width() - 466. - space, 36.);
    decision(ui, selector, v);
    if previous != v.decision {
        if let Some(Ok(s)) = &mut v.result {
            s.regroup(v.decision);
        }
        ui.ctx().request_discard("Switch flop decision");
    }
    heading(ui, q - vec2(0., 9.), "Decision", 15., MUTED);
    label(
        ui,
        q + vec2(0., 10.),
        format!("{} of {}", v.decision + 1, v.lines.len()),
        13.,
        TEXT,
    );
    let node = &data.tree.decisions()[v.decision];
    let actor = &v.lines[v.decision].actor;
    let seat = pos2(top.right() - 209. - space, q.y);
    if let Some(entry) = reopened {
        let area = rect(top.right() - 204., q.y - 18., 188., 36.);
        let title = "Compare saved report";
        let pick = button_response(ui, area, title, None);
        pick.widget_info(|| WidgetInfo::labeled(Role::Button, pick.enabled(), title));
        if v.focus_compare && pick.enabled() && pick.sense.is_focusable() {
            pick.request_focus();
            v.focus_compare = false;
        }
        if pick.clicked() {
            v.focus_compare = true;
            *dialog = Some(Dialog::compare(ui.ctx(), entry, node.line.clone()));
            ui.ctx().request_discard("Choose another saved report");
            return None;
        }
    }
    heading(ui, seat, actor, 14., MINT);
    let run = if complete {
        rect(end - 220., p.y - 10., 92., 38.)
    } else {
        rect(end - 158., p.y - 10., 158., 38.)
    };
    let run_label = if complete {
        "Run again"
    } else {
        "Run comparison"
    };
    if busy {
        label(ui, run.left_center(), "Study busy", 14., GOLD);
    } else if v.job.is_none() && button(ui, run, run_label, (!complete).then_some(MINT)) {
        v.result = None;
        match Job::start(ui.ctx(), data, picks) {
            Ok(job) => v.job = Some(job),
            Err(e) => v.result = Some(Err(e)),
        }
        ui.ctx().request_discard("Start comparison");
    }
    let finished = v.result.as_ref().and_then(|r| r.as_ref().ok());
    let batch = finished.map(|s| s.set.batch());
    let report = batch.map(|s| &s.reports[v.decision]);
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
        heading(ui, at + vec2(128., 0.), &text, 17., TEXT);
        readout(ui, rect(at.x, at.y - 12., 292., 24.), name, || {
            format!("{name}. {text} of all deals.")
        });
    }
    let note = if complete {
        "Shares of all deals. Only complete flops add chance × reach.    I for rows, Tab, Enter."
    } else {
        "Run a comparison to inspect individual flops without changing Study."
    };
    if let Some(result) = finished.filter(|r| r.reopened.is_some()) {
        if let Some(pass) = progress::controls(ui, top, result, busy) {
            match update::Job::start(ui.ctx(), data, result, v.decision, pass) {
                Ok(job) => v.updating = Some(job),
                Err(e) => v.notice = Some(e),
            }
            ui.ctx().request_discard("Update saved report");
            return None;
        }
    } else {
        label(ui, q + vec2(0., 69.), note, 14., MUTED);
        if let Some(batch) = batch {
            let time = solve_time(batch.seconds);
            readout(
                ui,
                rect(q.x, q.y + 56., top.width() - 186., 26.),
                "weight basis",
                || format!("{note} Original solve time {time}"),
            );
            right(
                ui,
                pos2(top.right() - 164., q.y + 69.),
                format!("Original solve time  ·  {time}"),
                14.,
                MINT,
            );
        }
    }
    let body = r.with_min_y(top.bottom() + 12.);
    match &mut v.result {
        Some(Err(error)) => {
            panel(ui, body);
            paragraph(ui, body.shrink(22.), error, CORAL);
            return None;
        }
        Some(Ok(s)) => {
            s.tabs(ui, p + vec2(212., 0.), v.decision);
            if button(
                ui,
                rect(end - 120., p.y - 10., 120., 38.),
                "Save report…",
                Some(MINT),
            ) {
                let mut setup = data.setup.clone();
                setup.line = node.line.clone();
                let header = Header {
                    name: String::new(),
                    setup,
                    boards: s.set.batch().runs.iter().map(|b| b.cards).collect(),
                    by: s.by,
                    focus: s.focus,
                };
                *dialog = Some(Dialog::save(
                    header,
                    s.cache.clone(),
                    s.set
                        .batch()
                        .runs
                        .iter()
                        .filter(|b| b.method.is_some())
                        .count(),
                ));
                ui.ctx().request_discard("Name flop report");
                return None;
            }
            if button(
                ui,
                rect(top.right() - 148., q.y + 53., 132., 32.),
                "Practice line",
                Some(MINT),
            ) {
                s.practice = Some(practice::Session::new(
                    ui,
                    s.focus.map(|i| &s.groups[i]),
                    &s.set.batch().reports[v.decision],
                ));
                ui.ctx().request_discard("Preview flop practice");
                return None;
            }
        }
        None => {}
    }
    if let Some(inspector) = table::show(ui, body, data, picks, v) {
        v.inspector = Some(inspector);
        ui.ctx().request_discard("Inspect selected flop");
    }
    None
}
