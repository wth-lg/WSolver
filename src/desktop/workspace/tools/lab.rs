mod chart;
mod export;
mod hands;
mod lines;
mod methods;
mod overview;
mod results;
mod sizes;
mod solve;

use crate::desktop::{
    fields,
    model::{Setup, chips, display_chips, schedule_name},
    paint::*,
};
use eframe::egui::*;
use sizes::Task;
use solve::{Draft, Job, Reply, Report, Trace};
use std::time::Duration;
use wsolver::{
    navigation::Action,
    postflop::{
        Trial,
        update::{Method, Predictive, Schedule},
    },
};

const LIMIT_FIELDS: [&str; 3] = ["Max rounds", "Gap (% pot)", "Limit (MiB)"];

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Standard(s) => schedule_name(s),
        Method::Predictive(Predictive::PcfrPlus) => "PCFR+",
        Method::Predictive(Predictive::PdcfrPlus) => "PDCFR+",
        Method::Predictive(Predictive::Half) => "Half",
    }
}

#[derive(Default, PartialEq, Clone, Copy)]
enum View {
    #[default]
    Single,
    Methods,
    Sizes,
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Comparison {
    #[default]
    Pair,
    All,
    Long {
        wop_first: bool,
    },
}

impl Comparison {
    fn long(self) -> bool {
        matches!(self, Self::Long { .. })
    }
}

fn trial_name(trial: Trial) -> &'static str {
    match trial {
        Trial::Regular(method) => method_name(method),
        Trial::Wop => "WOP-CFR",
    }
}

#[derive(Default)]
pub(super) struct Lab {
    lines: Option<Box<lines::Editor>>,
    draft: Draft,
    view: View,
    sizes: sizes::Comparison,
    comparison: Comparison,
    first_row: Option<usize>,
    copied_until: f64,
    methods: methods::Methods,
    share: bool,
    job: Option<Job>,
    trace: Trace,
    changes: Option<hands::Pair>,
    hands: Option<hands::Inspector>,
    inspector: Option<chart::Inspector>,
    result: Option<Report>,
    error: Option<String>,
    details: bool,
    query: String,
    selected: usize,
}

impl Lab {
    fn trials(&self) -> [Trial; 2] {
        let mut pair = self.methods.0.map(Trial::from);
        if let Comparison::Long { wop_first } = self.comparison {
            pair[1] = Trial::Wop;
            if wop_first {
                pair.swap(0, 1);
            }
        }
        pair
    }

    pub(super) fn method_notice(&self, long: bool) -> Option<(bool, &'static str)> {
        if self.lines.is_some() {
            Some((false, "Return to Solver lab and close Edit lines first."))
        } else if self.job.is_some() {
            Some((
                false,
                "Return to Solver lab to finish or cancel its current job.",
            ))
        } else if long != self.comparison.long()
            && self.trace.runs.iter().any(|run| run.finished.is_some())
        {
            Some((
                true,
                "Keep this setup and clear the current comparison results.",
            ))
        } else if long && self.comparison.long() && self.trace.runs[1].finished.is_some() {
            Some((
                true,
                "Reopen the long trial with the same results and run order.",
            ))
        } else if !self.trace.all.is_empty() {
            Some((
                true,
                "Reopen your nine results and pick two rows to compare.",
            ))
        } else if self.result.is_some() {
            Some((
                true,
                "Keep the current lab settings and close the single solve report.",
            ))
        } else {
            None
        }
    }

    pub(super) fn compare_methods(&mut self, ui: &Ui, long: bool) {
        if self.view != View::Methods {
            self.switch(ui, View::Methods);
        }
        if self.comparison.long() != long {
            self.clear_result();
        }
        if !long {
            self.comparison = Comparison::All;
        } else if !self.comparison.long() {
            self.comparison = Comparison::Long { wop_first: false };
        }
        self.error = None;
        self.details = false;
        self.inspector = None;
        self.hands = None;
    }

    fn reset(&mut self) {
        self.sizes.clear();
        self.clear_result();
    }

    fn clear_result(&mut self) {
        self.result = None;
        self.inspector = None;
        self.hands = None;
        self.first_row = None;
        self.copied_until = 0.;
        self.trace = Trace::default();
        self.changes = None;
        self.error = None;
        self.selected = 0;
        self.query.clear();
    }

    fn start(&mut self, job: Result<Job, String>) {
        self.clear_result();
        if self.view == View::Sizes {
            self.sizes.clear();
        }
        match job {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, study: &Setup) {
        if let Some(mut lines) = self.lines.take() {
            if lines.show(ui, body, self, study) {
                self.lines = Some(lines);
            } else {
                ui.ctx().request_discard("Return to Solver lab");
            }
            return;
        }
        if let Some(job) = &self.job {
            let reply = job.poll();
            self.trace = job.trace.lock().unwrap().clone();
            if let Some(reply) = reply {
                self.job = None;
                match reply {
                    Ok(Reply::Copy(draft)) => self.draft = draft,
                    Ok(Reply::Solved(report)) => self.result = Some(report),
                    Ok(Reply::Sizes(report)) => self.sizes.report = Some(report),
                    Ok(Reply::Methods) => self.load_pair(),
                    Err(e) => {
                        self.clear_result();
                        self.error = Some(e);
                    }
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(80));
            }
        }
        let left = body.with_max_x(body.left() + body.width() * 0.34);
        panel(ui, left);
        let r = left.shrink(16.);
        let mut form = ui.new_child(UiBuilder::new().max_rect(r));
        if self.job.is_some() {
            form.disable();
        }
        let enter = form.is_enabled()
            && !self.details
            && self.sizes.detail.is_none()
            && self.inspector.is_none()
            && self.hands.is_none()
            && form.memory(|m| {
                LIMIT_FIELDS
                    .iter()
                    .any(|name| m.has_focus(form.make_persistent_id(*name)))
            })
            && form.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        self.controls(&mut form, r, study);
        let output = body.with_min_x(left.right() + 14.);
        let enter = (self.view == View::Sizes && self.size_controls(ui, output)) || enter;
        let run = r.with_min_y(r.bottom() - 42.);
        if let Some(job) = &self.job {
            let action = if job.stopping() {
                "Stopping…"
            } else {
                "Cancel"
            };
            if button(ui, run, action, Some(CORAL)) {
                job.stop();
            }
        } else {
            let sizes = if self.sizes.task != Task::Compare && self.sizes.original.is_some() {
                "Restore"
            } else {
                "Compare sizes"
            };
            let (start, switch, next) = match self.view {
                View::Single => ("Run solver", sizes, View::Sizes),
                View::Methods if self.comparison == Comparison::All => {
                    ("Run all 9", sizes, View::Sizes)
                }
                View::Methods => ("Run both", sizes, View::Sizes),
                View::Sizes if self.sizes.task == Task::Add => {
                    ("Run test", "Single solve", View::Single)
                }
                View::Sizes if self.sizes.task == Task::Simplify => {
                    ("Run simplification", "Single solve", View::Single)
                }
                View::Sizes => ("Run comparison", "Single solve", View::Single),
            };
            let split = run.center().x;
            if button(ui, run.with_min_x(split + 4.), switch, None) {
                self.switch(ui, next);
                return;
            }
            let primary = run.with_max_x(split - 4.);
            if self.short_trial() {
                if button(ui, primary, "Set 3,000 rounds", Some(GOLD)) {
                    self.draft.rounds = "3000".into();
                    self.reset();
                    ui.ctx().request_discard("Allow time for the first average");
                }
            } else if button(ui, primary, start, Some(MINT)) || enter {
                let [first, _] = self.methods.0;
                self.start(self.draft.configured().and_then(|spot| {
                    let ctx = ui.ctx().clone();
                    if self.view == View::Sizes {
                        self.sizes.run(ctx, spot, first, self.share)
                    } else {
                        let order = if self.view != View::Methods {
                            solve::Order::Single(first)
                        } else if self.comparison == Comparison::All {
                            solve::Order::All(self.methods.lineup())
                        } else {
                            solve::Order::Pair(self.trials())
                        };
                        Job::solve(ctx, spot, order, self.share)
                    }
                }));
                ui.ctx().request_repaint();
            }
        }
        if self.view != View::Sizes && self.job.as_ref().is_some_and(Job::stopping) {
            self.clear_result();
            panel(ui, output);
            heading(ui, output.min + vec2(18., 30.), "Stopping…", 20., MUTED);
            return;
        }
        match self.view {
            View::Single => self.results(ui, output),
            View::Sizes => self.size_results(ui, output),
            View::Methods => self.method_results(ui, output),
        }
        if self.details {
            self.details = self.model_details(ui.ctx());
        } else if let Some(mut inspector) = self.inspector.take()
            && inspector.show(ui.ctx(), self)
        {
            self.inspector = Some(inspector);
        } else if let Some(mut hands) = self.hands.take()
            && let Some(pair) = &self.changes
            && hands.show(ui.ctx(), self, pair)
        {
            self.hands = Some(hands);
        }
    }

    fn short_trial(&self) -> bool {
        self.comparison.long()
            && self
                .draft
                .rounds
                .trim()
                .parse()
                .is_ok_and(|n| (1..Trial::Wop.first_average()).contains(&n))
    }

    fn switch(&mut self, ui: &Ui, view: View) {
        self.clear_result();
        self.view = view;
        self.comparison = Comparison::Pair;
        if view == View::Sizes
            && let Some(original) = self.sizes.original.take()
        {
            self.draft = original;
        }
        ui.ctx().request_discard("Switch lab mode");
    }

    fn controls(&mut self, ui: &mut Ui, r: Rect, study: &Setup) {
        let p = r.min;
        let w = r.width();
        let step = (w + 6.) / 3.;
        let slot = |i: usize, y| rect(p.x + i as f32 * step, y, step - 6., 33.);
        heading(ui, p + vec2(0., 13.), "Solver lab", 21., TEXT);
        self.details |= button(ui, rect(r.right() - 84., p.y, 84., 28.), "Details", None);
        let copy = rect(r.right() - 192., p.y, 101., 28.);
        let copied = self.draft.source.starts_with("Study");
        if button(ui, copy, "Copy Study", copied.then_some(BLUE)) {
            self.reset();
            self.start(Job::copy(ui.ctx().clone(), study));
            ui.ctx().request_discard("Copy Study setup");
            return;
        }
        let examples = [
            ("River bluff", Draft::default as fn() -> Draft),
            ("Flop shove", Draft::flop),
            ("Suited flop", Draft::suited),
        ];
        for (i, (name, load)) in examples.into_iter().enumerate() {
            let active = (self.draft.source == name).then_some(BLUE);
            if button(ui, slot(i, p.y + 36.), name, active) {
                self.reset();
                self.draft = load();
                ui.ctx().request_discard("Load lab setup");
                return;
            }
        }
        self.draft.preview(ui, r);
        let y = r.bottom() - 277.;
        let pair = self.view == View::Methods;
        let (title, switch, next) = if pair {
            (
                if self.job.is_none() && !self.trace.all.is_empty() {
                    "Inspect pair"
                } else if self.comparison == Comparison::All {
                    "First two runs"
                } else {
                    "Run in order"
                },
                "Single solve",
                View::Single,
            )
        } else {
            ("Method", "Compare methods", View::Methods)
        };
        heading(ui, pos2(p.x, y), title, 15., TEXT);
        if self.view == View::Single
            && button(
                ui,
                rect(r.right() - 240., y - 14., 84., 28.),
                "Edit lines",
                None,
            )
        {
            self.lines = Some(Box::new(lines::Editor::open()));
            ui.ctx().request_discard("Edit betting lines");
            return;
        }
        if button(ui, rect(r.right() - 150., y - 14., 150., 28.), switch, None) {
            self.switch(ui, next);
            return;
        }
        let edit = self.draft.settings(
            ui,
            r,
            &mut self.methods,
            &mut self.share,
            pair.then_some(&mut self.comparison),
        );
        if edit.method && !edit.limits && !self.trace.all.is_empty() {
            self.load_pair();
            ui.ctx().request_discard("Inspect a different pair");
        } else if edit.limits || edit.method {
            if self.sizes.task != Task::Compare {
                self.sizes.invalidate();
                self.clear_result();
            } else {
                self.reset();
            }
            if edit.oversized {
                self.error = Some("Enter a shorter number. The pasted value was cleared.".into());
            }
            ui.ctx().request_discard("Changed lab settings");
        }
    }
}

struct SettingsEdit {
    method: bool,
    limits: bool,
    oversized: bool,
}

impl Draft {
    fn preview(&self, ui: &Ui, r: Rect) {
        let p = r.min;
        let s = &self.spot;
        let street = ["Flop start", "Turn start", "River start"][self.board.len() - 3];
        heading(ui, p + vec2(0., 86.), street, 15., MINT);
        right(ui, pos2(r.right(), p.y + 86.), self.source, 14., TEXT);
        let h = ((r.height() - 520.) * 0.16 + 50.).clamp(50., 80.);
        for (i, &c) in self.board.iter().enumerate() {
            let x = p.x + i as f32 * (h * 0.74 + 7.);
            card(ui, rect(x, p.y + 102., h * 0.74, h), c);
        }
        readout(
            ui,
            rect(p.x, p.y + 76., r.width(), h + 63.),
            "lab setup",
            || {
                format!(
                    "{}. {street}. {}. Pot {} big blinds. Stack {} big blinds.",
                    self.source,
                    card_names(&self.board),
                    chips(s.pot),
                    chips(s.stack)
                )
            },
        );
        let y = p.y + 102. + h;
        let amounts = format!(
            "Pot  {} bb     ·     Stack  {} bb",
            chips(s.pot),
            chips(s.stack)
        );
        label(ui, pos2(p.x, y + 19.), amounts, 15., TEXT);
        for (i, (seat, range)) in [("OOP", &s.oop_range), ("IP", &s.ip_range)]
            .iter()
            .enumerate()
        {
            let y = y + 45. + i as f32 * 22.;
            heading(ui, pos2(p.x, y), seat, 14., MUTED);
            let preview = range.trim_start();
            let mut value: String = preview.chars().take(24).collect();
            let trimmed = value.len() < preview.len();
            value = value.replace(char::is_whitespace, " ");
            if trimmed {
                value.push('…');
            }
            label(ui, pos2(p.x + 47., y), value, 14., TEXT);
        }
    }

    fn settings(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        methods: &mut methods::Methods,
        sharing: &mut bool,
        mode: Option<&mut Comparison>,
    ) -> SettingsEdit {
        let p = r.min;
        let w = r.width();
        let y = r.bottom() - 277.;
        let step = (w + 6.) / 3.;
        let s = &self.spot;
        let pair = mode.is_some();
        let method = methods.controls(ui, rect(p.x, y + 20., w, 69.), mode);
        let mut changed = false;
        let mut oversized = false;
        let half = (w + 6.) / 2.;
        for (share, name) in [(false, "Separate suits"), (true, "Share suits")] {
            let area = rect(p.x + if share { half } else { 0. }, y + 95., half - 6., 31.);
            let active = (*sharing == share).then_some(BLUE);
            if button(ui, area, name, active) && *sharing != share {
                *sharing = share;
                changed = true;
            }
        }
        for (i, (name, field)) in LIMIT_FIELDS
            .into_iter()
            .zip([&mut self.rounds, &mut self.target, &mut self.memory])
            .enumerate()
        {
            let area = rect(p.x + i as f32 * step, y + 153., step - 6., 33.);
            label(ui, area.left_top() - vec2(0., 13.), name, 13., MUTED);
            ui.ctx()
                .accesskit_node_builder(ui.make_persistent_id(name), |node| node.set_label(name));
            changed |= fields::input(ui, area, name, field, false);
            if field.len() > 48 {
                *field = String::new();
                oversized = true;
            }
        }
        let unit = if pair { "method" } else { "solve" };
        let limits = format!(
            "{} s per {unit}   ·   Thread limit  {}",
            s.max_seconds.unwrap_or(60.),
            s.threads
        );
        label(ui, pos2(p.x, y + 209.), limits, 14., MUTED);
        SettingsEdit {
            method,
            limits: changed,
            oversized,
        }
    }
}

impl Lab {
    fn model_details(&self, ctx: &Context) -> bool {
        let s = &self.draft.spot;
        let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(15);
        let modal = Modal::new(Id::unique("solver lab details")).frame(frame);
        let popup = modal.show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.;
            ui.set_width(560.);
            ui.heading("Street-start model");
            ui.label("The solver prepares runouts in a private thread pool. It can reuse those threads to split training across many possible next cards. Small branches and fixed rivers train on one thread.");
            ui.label("Stock and DCFR discount earlier rounds differently. HS uses the planned round limit. CFR+ and DCFR+ reset negative regrets to zero. The lab uses f32, with no locks or rake.");
            ui.label("Suits can share work only if swapping them preserves the board and both weighted ranges. Every card still counts. Grouping changes the order of f32 sums, so strategies and stopping rounds can differ.");
            if self.comparison.long() { ui.label("WOP-CFR learns for 500 rounds before averaging. Each round still takes time. The first measurement uses only round 501."); }
            ui.label("PCFR+, PDCFR+ and Half forecast the next regret at each decision. They make no prediction about your opponent. Half uses half the signal and is experimental.");
            ui.label("Forecasts add a third array to regrets and average strategies (+50% learned bytes). Estimates also include working buffers. Peak app memory can be higher.");
            ui.separator();
            ScrollArea::vertical().max_height(if self.comparison.long(){260.}else{305.}).show(ui, |ui| {
                for (run, method) in self.trace.runs.iter().zip(self.trials()) {
                    if let Some(memory) = run.memory && let Some(physical) = memory.physical {
                        memory_details(ui, method, memory.learned, physical, memory.estimate);
                        ui.separator();
                    }
                }
                for (seat, range) in [("Out of position", &s.oop_range), ("In position", &s.ip_range)] {
                    ui.strong(seat);
                    if range.len() <= fields::INLINE_BYTES {
                        ui.label(range);
                    } else if ui.button(format!("Copy full range ({} bytes)", range.len())).clicked() {
                        ctx.copy_text(range.clone());
                    }
                }
                ui.separator();
                let threshold = s.allin_threshold * 100.;
                ui.label(format!("Raise cap per street  {} · All-in threshold {threshold}% of stack", s.raise_cap));
                ui.label("Percentages use the pot after calling. Raises can also use a multiple of the bet or a total in bb. Geometric bets aim to get all-in by the river.");
                for (street, first, second) in [
                    ("Flop", s.flop.as_ref(), s.flop_ip.as_ref()),
                    ("Turn", s.turn.as_ref(), s.turn_ip.as_ref()),
                    ("River", Some(&s.river), s.river_ip.as_ref()),
                ] {
                    let Some(m) = first else { continue };
                    for (seat, menu) in [("OOP", m), ("IP", second.unwrap_or(m))] {
                        menu_line(ui, ui.visuals().text_color(), |amount| {
                            format!("{street}  ·  {seat}     {}", sizes(menu, amount))
                        });
                    }
                }
            });
            if ui.button("Close").clicked() {
                ui.close();
            }
        });
        !popup.should_close()
    }
}

fn memory_details(
    ui: &mut Ui,
    method: impl Into<Trial>,
    learned: usize,
    physical: usize,
    estimate: usize,
) {
    ui.strong(format!(
        "{}   ·   Learned arrays in bytes",
        trial_name(method.into())
    ));
    ui.label(format!(
        "Separate suits  {}    This run  {}    Saved  {}",
        bytes(physical),
        bytes(learned),
        bytes(physical - learned)
    ));
    ui.label(format!("Training estimate   {} bytes", bytes(estimate)));
}

fn bytes(n: usize) -> String {
    let mut text = n.to_string();
    let mut cut = text.len();
    while cut > 3 {
        cut -= 3;
        text.insert(cut, ',');
    }
    text
}

fn menu_line(ui: &mut Ui, color: Color32, line: impl Fn(fn(f32) -> String) -> String) {
    let shown = line(display_chips);
    let exact = line(chips);
    let rounded = shown != exact;
    let response = ui.colored_label(color, shown);
    if rounded {
        response.on_hover_text(format!("Before rounding\n{exact}"));
    }
}

fn opening_label(ui: &Ui, p: Pos2, a: &Action, column: usize, size: f32) -> Color32 {
    let (name, color) = study_action(a, column);
    let bounds = ui
        .painter()
        .text(p, Align2::LEFT_CENTER, &name, bold(size), color);
    let exact = action(a, column).0;
    if name != exact {
        ui.interact(
            bounds,
            ui.make_persistent_id(("opening", column)),
            Sense::hover(),
        )
        .on_hover_text(format!("Before rounding\n{exact} bb"));
    }
    color
}

fn sizes(m: &chop_solver::spot::Menu, amount: fn(f32) -> String) -> String {
    let mut labels = vec!["Check".to_owned()];
    for (action, pct, bb) in [
        ("Bet", &m.bet, &m.bet_chips),
        ("Raise", &m.raise, &m.raise_chips),
    ] {
        labels.extend(pct.iter().map(|n| format!("{action} {n}%")));
        labels.extend(bb.iter().map(|&n| format!("{action} {} bb", amount(n))));
    }
    if m.bet_geometric {
        labels.push("Geometric bet".into());
    }
    labels.extend(m.raise_x.iter().map(|n| format!("Raise {n}×")));
    if m.allin {
        labels.push("All-in".into());
    }
    labels.join("   ·   ")
}
