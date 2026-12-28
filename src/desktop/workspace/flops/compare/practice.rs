//! One transient set on the comparison's selected line. Only Next changes the draws.
mod play;

use super::{Line, SEAT, drill, percent, table};
use crate::desktop::paint::*;
use drill::Unavailable;
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};
use wsolver::reports::flops::strategy::{Report, Status};

#[derive(Clone, Copy)]
enum Stage {
    Preview,
    Playing {
        draws: [f64; 2],
        choice: Option<usize>,
    },
    Summary,
}

pub(super) struct Session {
    stage: Stage,
    size: usize,
    answered: usize,
    cost: f64,
    changed: u64,
    last_frame: u64,
}

fn unit() -> f64 {
    let bits = RandomState::new().hash_one(()) >> 11;
    bits as f64 / (1_u64 << 53) as f64
}

pub(super) fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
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
}

impl Session {
    pub fn new(ui: &Ui) -> Self {
        Self {
            stage: Stage::Preview,
            size: 0,
            answered: 0,
            cost: 0.,
            changed: ui.ctx().cumulative_frame_nr(),
            last_frame: ui.ctx().cumulative_frame_nr(),
        }
    }

    fn change(&mut self, ui: &Ui, stage: Stage) {
        self.stage = stage;
        self.changed = ui.ctx().cumulative_frame_nr();
        ui.ctx().request_discard("Change flop practice step");
    }

    fn draw(&mut self, ui: &Ui) {
        self.change(
            ui,
            Stage::Playing {
                draws: [unit(), unit()],
                choice: None,
            },
        );
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        set: &drill::Set,
        index: usize,
        line: &Line,
        method: &str,
    ) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        if frame > self.last_frame + 1 {
            // Returning from a different page restores focus without drawing another hand.
            self.changed = frame;
        }
        self.last_frame = frame;
        let ui = &ui.new_child(
            UiBuilder::new()
                .max_rect(r)
                .id_salt(("flop practice", self.changed)),
        );
        let first = self.changed == frame;
        // Prevent a held key or activation on a discarded pass from answering the next hand.
        let ready = !first
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !Popup::is_any_open(ui.ctx())
            && !ui.ctx().text_edit_focused()
            && ui.input(|i| i.focused)
            && !repeating(ui);
        let key = |k| ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let bar = r.shrink(10.).with_max_y(r.top() + 50.);
        // Returning here leaves the pointer over the report title, away from Run.
        let back = rect(bar.left(), bar.center().y - 18., 147., 36.);
        label(ui, back.right_center() + vec2(10., 0.), "Esc", 14., MUTED);
        let p = bar.left_center() + vec2(220., 0.);
        heading(ui, p, "Flop practice", 26., TEXT);
        if (button(ui, back, "Back to report", None) && ready) || key(Key::Escape) {
            return false;
        }
        let body = r.with_min_y(r.top() + 62.);
        let report = &set.batch().reports[index];
        let keys: Vec<_> = report.line.iter().map(String::as_str).collect();
        let source = set.line(&keys);
        match self.stage {
            Stage::Preview => {
                if let Some(n) = preview(ui, body, line, report, source, first)
                    && ready
                {
                    self.size = n;
                    self.draw(ui);
                }
            }
            Stage::Playing { draws, choice } => {
                let Ok(deal) = source.and_then(|l| l.deal(draws[0], draws[1])) else {
                    heading(
                        ui,
                        body.center_top() + vec2(-180., 60.),
                        "Deal unavailable. Return to the report.",
                        18.,
                        GOLD,
                    );
                    return true;
                };
                let number = self.answered + usize::from(choice.is_none());
                let progress = format!("Deal {number} of {}", self.size);
                heading(ui, p + vec2(205., 0.), &progress, 16., MINT);
                for i in 0..self.size {
                    let color = if i < self.answered { MINT } else { LINE };
                    ui.painter().rect_filled(
                        rect(p.x + 330. + i as f32 * 23., p.y - 3., 19., 6.),
                        3,
                        color,
                    );
                }
                let moves = play::felt(ui, body, &line.title, &deal.question, &progress);
                if let Some(i) = choice {
                    let answer = deal.answer(&deal.question.actions[i].0).unwrap();
                    let last = self.answered == self.size;
                    let next = play::feedback(ui, moves, line, &answer, method, last, first);
                    if ready && (next || key(Key::N)) {
                        if last {
                            self.change(ui, Stage::Summary)
                        } else {
                            self.draw(ui)
                        }
                    }
                } else if let Some(i) = play::choose(ui, moves, line, key)
                    && ready
                {
                    let answer = deal.answer(&deal.question.actions[i].0).unwrap();
                    self.answered += 1;
                    self.cost += answer.loss;
                    self.change(
                        ui,
                        Stage::Playing {
                            draws,
                            choice: Some(i),
                        },
                    );
                }
            }
            Stage::Summary => {
                let area = sheet(ui, body, line, report.player);
                let total = format!("{} deals complete", self.answered);
                let cost = format!("{} bb total EV cost", bb(self.cost));
                let average = format!("{} bb per deal", bb(self.cost / self.answered as f64));
                let note = "Cost compares your choices with the best measured move for each hand.";
                heading(ui, area.min + vec2(0., 102.), &total, 24., TEXT);
                heading(ui, area.min + vec2(0., 164.), &cost, 30., MINT);
                heading(ui, area.min + vec2(0., 205.), &average, 20., TEXT);
                label(ui, area.min + vec2(0., 253.), note, 16., MUTED);
                readout(ui, area, "summary", || {
                    format!("{total}. {cost}. {average}. {note}")
                });
                if primary(ui, area.left_bottom() - vec2(0., 44.), "Finish", first) && ready {
                    return false;
                }
            }
        }
        true
    }
}

fn bb(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.0001 || x.abs() >= 1e5 {
        format!("{x:.3e}")
    } else {
        format!("{x:.4}")
    }
}

fn primary(ui: &Ui, p: Pos2, title: &str, focus: bool) -> bool {
    let b = button_response(ui, rect(p.x, p.y, 164., 44.), title, Some(MINT));
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), title));
    if focus {
        b.request_focus();
    }
    b.clicked()
}

fn sheet(ui: &Ui, r: Rect, line: &Line, seat: usize) -> Rect {
    let card = Rect::from_center_size(r.center(), vec2(780., 424.));
    panel(ui, card);
    let area = card.shrink(32.);
    let title = format!("{} to act    ·    {}", SEAT[seat], line.title);
    let header = area.with_max_y(area.top() + 38.);
    table::fit(ui, header, &title, 19., MINT);
    readout(ui, header, "line", || title.clone());
    ui.painter()
        .hline(area.x_range(), area.top() + 53., Stroke::new(1., LINE));
    area
}

fn preview(
    ui: &Ui,
    r: Rect,
    line: &Line,
    report: &Report,
    source: Result<drill::Line<'_>, Unavailable>,
    first: bool,
) -> Option<usize> {
    let area = sheet(ui, r, line, report.player);
    let at = |y| area.min + vec2(0., y);
    let mut omitted = [0; 6];
    for row in &report.rows {
        let i = match row.status {
            Status::Complete(_) => continue,
            Status::Blocked => 0,
            Status::Unreached => 1,
            Status::MissedTarget => 2,
            Status::Cancelled => 3,
            Status::Expired => 4,
            Status::MissingEv | Status::Failed(_) => 5,
        };
        omitted[i] += 1;
    }
    let why = omitted
        .iter()
        .zip([
            "blocked",
            "unreached",
            "off target",
            "stopped",
            "expired",
            "unpriced",
        ])
        .filter(|(n, _)| **n > 0)
        .map(|(n, s)| format!("{n} {s}"))
        .collect::<Vec<_>>()
        .join("  ·  ");
    let exclusions = if why.is_empty() {
        "All selected boards reached this decision and met the target.".into()
    } else {
        format!("Excluded   {why}")
    };
    let support = match source {
        Ok(l) => l.support(),
        Err(e) => {
            let reason = match e {
                Unavailable::Forced => "There’s only one legal move. Choose a different decision.",
                Unavailable::NoCompleteBoards => {
                    "No complete boards here. Check the rows or try another decision."
                }
                Unavailable::MemoryLimit => {
                    "Practice ran out of memory for this line. Try fewer flops or narrower ranges."
                }
                Unavailable::MissingValues { .. } => {
                    "Some moves have no price. No hands were dropped to make a set."
                }
                _ => "This decision is unavailable. Try another line.",
            };
            heading(ui, at(100.), "No practice on this line", 24., GOLD);
            label(ui, at(153.), reason, 17., TEXT);
            label(ui, at(199.), &exclusions, 15., MUTED);
            readout(ui, area, "reason", || format!("{reason} {exclusions}"));
            return None;
        }
    };
    let count = format!(
        "{} of {} boards   ·   {} board–hand pair{}",
        support.boards,
        report.rows.len(),
        support.hands,
        if support.hands == 1 { "" } else { "s" }
    );
    let weight = format!(
        "This decision on these flops   ·   {} of all deals",
        percent(support.reached_mass)
    );
    let how = "We draw from all qualifying picks, weighted by flop chance × line reach.";
    let hands = "Both players’ earlier moves and card removal affect which hands you see.";
    let note =
        "Groups don’t limit draws. Deals can repeat. This set stays out of Practice history.";
    heading(ui, at(90.), &count, 24., TEXT);
    label(ui, at(125.), &exclusions, 15., MUTED);
    heading(ui, at(246.), &weight, 17., MINT);
    label(ui, at(280.), how, 16., TEXT);
    label(ui, at(308.), hands, 16., TEXT);
    label(ui, at(342.), note, 15., MUTED);
    readout(ui, area, "pool", || {
        format!("{count}. {exclusions}. {weight}. {how} {hands} {note}")
    });
    if primary(ui, at(158.), "5 deals", first) {
        Some(5)
    } else if button(
        ui,
        rect(area.left() + 178., at(158.).y, 164., 44.),
        "10 deals",
        None,
    ) {
        Some(10)
    } else {
        None
    }
}
