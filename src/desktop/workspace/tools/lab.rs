mod results;
mod solve;

use crate::desktop::{
    fields,
    model::{Setup, chips},
    paint::*,
};
use eframe::egui::*;
use solve::{Draft, Job, Reply, Report, Trace};
use std::time::Duration;
use wsolver::postflop::update::Schedule;

const SCHEDULES: [Schedule; 3] = [Schedule::Stock, Schedule::Hs15, Schedule::Hs30];

#[derive(Default)]
pub(super) struct Lab {
    draft: Draft,
    schedule: usize,
    job: Option<Job>,
    trace: Trace,
    result: Option<Report>,
    error: Option<String>,
    details: bool,
    query: String,
    selected: usize,
}

impl Default for Draft {
    fn default() -> Self {
        Self::example(false)
    }
}

impl Lab {
    fn reset(&mut self) {
        self.result = None;
        self.trace = Trace::default();
        self.error = None;
        self.selected = 0;
        self.query.clear();
    }

    fn start(&mut self, job: Result<Job, String>) {
        self.reset();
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
        } else if button(ui, run, "Run solver", Some(MINT)) {
            self.start(
                self.draft
                    .configured()
                    .and_then(|spot| Job::solve(ui.ctx().clone(), spot, SCHEDULES[self.schedule])),
            );
            ui.ctx().request_repaint();
        }
        self.results(ui, body.with_min_x(left.right() + 14.));
        if self.details {
            self.details = self.draft.details(ui.ctx());
        }
    }

    fn controls(&mut self, ui: &mut Ui, r: Rect, study: &Setup) {
        let p = r.min;
        let w = r.width();
        let step = (w + 6.) / 3.;
        let slot = |i: usize, y| rect(p.x + i as f32 * step, y, step - 6., 33.);
        heading(ui, p + vec2(0., 13.), "Solver lab", 21., TEXT);
        self.details |= button(ui, rect(r.right() - 84., p.y, 84., 28.), "Details", None);
        for (i, name) in ["River bluff", "Flop shove", "Copy Study"]
            .iter()
            .enumerate()
        {
            let key = if i == 2 { "Study" } else { name };
            let active = self.draft.source.starts_with(key).then_some(BLUE);
            if button(ui, slot(i, p.y + 41.), name, active) {
                if i == 2 {
                    self.start(Job::copy(ui.ctx().clone(), study));
                } else {
                    self.reset();
                    self.draft = Draft::example(i == 1);
                }
                ui.ctx().request_discard("Load lab setup");
                return;
            }
        }
        let d = &mut self.draft;
        let s = &d.spot;
        let street = ["Flop start", "Turn start", "River start"][d.board.len() - 3];
        heading(ui, p + vec2(0., 98.), street, 15., MINT);
        right(ui, pos2(r.right(), p.y + 98.), d.source, 14., TEXT);
        let h = ((r.height() - 520.) * 0.16 + 54.).clamp(54., 80.);
        for (i, &c) in d.board.iter().enumerate() {
            let x = p.x + i as f32 * (h * 0.74 + 7.);
            card(ui, rect(x, p.y + 117., h * 0.74, h), c);
        }
        let y = p.y + 117. + h;
        let amounts = format!(
            "Pot  {} bb     ·     Stack  {} bb",
            chips(s.pot),
            chips(s.stack)
        );
        label(ui, pos2(p.x, y + 24.), amounts, 15., TEXT);
        for (i, (seat, range)) in [("OOP", &s.oop_range), ("IP", &s.ip_range)]
            .iter()
            .enumerate()
        {
            let y = y + 54. + i as f32 * 24.;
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
        let y = r.bottom() - 238.;
        heading(ui, pos2(p.x, y), "DCFR schedule", 15., TEXT);
        let mut changed = false;
        let mut oversized = false;
        for (i, name) in ["Stock", "HS-15", "HS-30"].iter().enumerate() {
            let active = (self.schedule == i).then_some(BLUE);
            if button(ui, slot(i, y + 17.), name, active) && self.schedule != i {
                self.schedule = i;
                changed = true;
            }
        }
        let tip = "Stock is fixed. HS uses the round limit.";
        label(ui, pos2(p.x, y + 69.), tip, 14., MUTED);
        for (i, (name, field)) in [
            ("Max rounds", &mut d.rounds),
            ("Gap (% pot)", &mut d.target),
            ("Limit (MiB)", &mut d.memory),
        ]
        .into_iter()
        .enumerate()
        {
            let area = slot(i, y + 114.);
            label(ui, area.left_top() - vec2(0., 13.), name, 13., MUTED);
            changed |= fields::input(ui, area, name, field, false);
            if field.len() > 48 {
                *field = String::new();
                oversized = true;
            }
        }
        let limits = format!(
            "{} s limit   ·   Thread limit  {}",
            s.max_seconds.unwrap_or(60.),
            s.threads
        );
        label(ui, pos2(p.x, y + 170.), limits, 14., MUTED);
        if changed {
            self.reset();
            if oversized {
                self.error = Some("Enter a shorter number. The pasted value was cleared.".into());
            }
            ui.ctx().request_discard("Changed lab settings");
        }
    }
}

impl Draft {
    fn details(&self, ctx: &Context) -> bool {
        let s = &self.spot;
        let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(15);
        let modal = Modal::new(Id::unique("solver lab details")).frame(frame);
        let popup = modal.show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.;
            ui.set_width(560.);
            ui.heading("Street-start model");
            ui.label("The solver prepares runouts in a private thread pool. It can reuse those threads to split training across many possible next cards. Small branches and fixed rivers train on one thread.");
            ui.label("Both players use f32 and every physical runout counts, with no suit merging, locks or rake.");
            ui.label("Estimated memory covers the trainer’s logical buffers. The app also needs space for setup and other allocations.");
            ui.separator();
            ScrollArea::vertical().max_height(340.).show(ui, |ui| {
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
