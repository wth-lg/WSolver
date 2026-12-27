mod results;
mod sizes;
mod solve;

use crate::desktop::{
    fields,
    model::{Setup, chips, schedule_name},
    paint::*,
};
use eframe::egui::*;
use solve::{Draft, Job, Reply, Report, Trace};
use std::time::Duration;
use wsolver::postflop::update::Schedule;

const SCHEDULES: [Schedule; 6] = [
    Schedule::Stock,
    Schedule::Hs15,
    Schedule::Hs30,
    Schedule::CfrPlus,
    Schedule::DcfrPlus,
    Schedule::Dcfr,
];

#[derive(Default)]
pub(super) struct Lab {
    draft: Draft,
    comparing: bool,
    sizes: sizes::Comparison,
    schedule: usize,
    share: bool,
    job: Option<Job>,
    trace: Trace,
    result: Option<Report>,
    error: Option<String>,
    details: bool,
    query: String,
    selected: usize,
}

impl Lab {
    fn reset(&mut self) {
        self.sizes.clear();
        self.clear_result();
    }

    fn clear_result(&mut self) {
        self.result = None;
        self.trace = Trace::default();
        self.error = None;
        self.selected = 0;
        self.query.clear();
    }

    fn start(&mut self, job: Result<Job, String>) {
        self.clear_result();
        if self.comparing {
            self.sizes.clear();
        }
        match job {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, study: &Setup) {
        if let Some(job) = &self.job {
            let reply = job.poll();
            self.trace = job.trace.lock().unwrap().clone();
            if let Some(reply) = reply {
                self.job = None;
                match reply {
                    Ok(Reply::Copy(draft)) => self.draft = draft,
                    Ok(Reply::Solved(report)) => self.result = Some(report),
                    Ok(Reply::Compared(report)) => self.sizes.report = Some(report),
                    Err(e) => self.error = Some(e),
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
        self.controls(&mut form, r, study);
        let output = body.with_min_x(left.right() + 14.);
        let enter = self.comparing && self.size_controls(ui, output);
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
            let (start, switch) = if self.comparing {
                ("Run comparison", "Single solve")
            } else {
                ("Run solver", "Compare sizes")
            };
            let split = run.center().x;
            if button(ui, run.with_min_x(split + 4.), switch, None) {
                self.clear_result();
                self.comparing = !self.comparing;
                if let Some(original) = self.sizes.original.take() {
                    self.draft = original;
                }
                ui.ctx().request_discard("Switch lab mode");
                return;
            }
            if button(ui, run.with_max_x(split - 4.), start, Some(MINT)) || enter {
                let schedule = SCHEDULES[self.schedule];
                self.start(self.draft.configured().and_then(|spot| {
                    let ctx = ui.ctx().clone();
                    if self.comparing {
                        self.sizes.run(ctx, spot, schedule, self.share)
                    } else {
                        Job::solve(ctx, spot, schedule, self.share)
                    }
                }));
                ui.ctx().request_repaint();
            }
        }
        if self.comparing {
            self.size_results(ui, output);
        } else {
            self.results(ui, output);
        }
        if self.details {
            self.details = self.model_details(ui.ctx());
        }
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
        let d = &mut self.draft;
        let s = &d.spot;
        let street = ["Flop start", "Turn start", "River start"][d.board.len() - 3];
        heading(ui, p + vec2(0., 86.), street, 15., MINT);
        right(ui, pos2(r.right(), p.y + 86.), d.source, 14., TEXT);
        let h = ((r.height() - 520.) * 0.16 + 50.).clamp(50., 80.);
        for (i, &c) in d.board.iter().enumerate() {
            let x = p.x + i as f32 * (h * 0.74 + 7.);
            card(ui, rect(x, p.y + 102., h * 0.74, h), c);
        }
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
        let y = r.bottom() - 277.;
        heading(ui, pos2(p.x, y), "Method & suit storage", 15., TEXT);
        let mut changed = false;
        let mut oversized = false;
        for (i, method) in SCHEDULES.into_iter().enumerate() {
            let name = schedule_name(method);
            let active = (self.schedule == i).then_some(BLUE);
            let cell = slot(i % 3, y + 17. + 39. * (i / 3) as f32);
            if button(ui, cell, name, active) && self.schedule != i {
                self.schedule = i;
                changed = true;
            }
        }
        let half = (w + 6.) / 2.;
        for (share, name) in [(false, "Separate suits"), (true, "Share suits")] {
            let area = rect(p.x + if share { half } else { 0. }, y + 95., half - 6., 31.);
            let active = (self.share == share).then_some(BLUE);
            if button(ui, area, name, active) && self.share != share {
                self.share = share;
                changed = true;
            }
        }
        for (i, (name, field)) in [
            ("Max rounds", &mut d.rounds),
            ("Gap (% pot)", &mut d.target),
            ("Limit (MiB)", &mut d.memory),
        ]
        .into_iter()
        .enumerate()
        {
            let area = slot(i, y + 153.);
            label(ui, area.left_top() - vec2(0., 13.), name, 13., MUTED);
            changed |= fields::input(ui, area, name, field, false);
            if field.len() > 48 {
                *field = String::new();
                oversized = true;
            }
        }
        let limits = format!(
            "{} s per solve   ·   Thread limit  {}",
            s.max_seconds.unwrap_or(60.),
            s.threads
        );
        label(ui, pos2(p.x, y + 209.), limits, 14., MUTED);
        if changed {
            self.reset();
            if oversized {
                self.error = Some("Enter a shorter number. The pasted value was cleared.".into());
            }
            ui.ctx().request_discard("Changed lab settings");
        }
    }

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
            ui.label("Learned arrays store regrets and average strategies. The logical estimate includes these arrays and working buffers. Peak app memory can be higher.");
            ui.separator();
            ScrollArea::vertical().max_height(305.).show(ui, |ui| {
                if let (Some(report), Some(memory)) = (&self.result, self.trace.memory) {
                    let separate = report.outcome.layout.estimate().payload_bytes;
                    let saved = bytes(separate - memory.learned);
                    let learned = bytes(memory.learned);
                    let separate = bytes(separate);
                    ui.strong("Learned arrays in bytes");
                    ui.label(format!("Separate suits  {separate}     This run  {learned}     Saved  {saved}"));
                    ui.separator();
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
                        ui.label(format!("{street}  ·  {seat}     {}", sizes(menu)));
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

fn bytes(n: usize) -> String {
    let mut text = n.to_string();
    let mut cut = text.len();
    while cut > 3 {
        cut -= 3;
        text.insert(cut, ',');
    }
    text
}

fn sizes(m: &chop_solver::spot::Menu) -> String {
    let mut labels = vec!["Check".to_owned()];
    for (action, pct, bb) in [
        ("Bet", &m.bet, &m.bet_chips),
        ("Raise", &m.raise, &m.raise_chips),
    ] {
        labels.extend(pct.iter().map(|n| format!("{action} {n}%")));
        labels.extend(bb.iter().map(|n| format!("{action} {n} bb")));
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
