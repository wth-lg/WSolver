//! One transient set on the comparison's selected line. Only Next changes the draws.
mod play;

use super::{Line, SEAT, drill, groups::Group, percent, table};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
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

// Freeze the highlighted physical picks, including omitted boards for coverage.
// The group is opt-in each time Practice line opens, even on a restored report.
struct Focus {
    label: String,
    boards: Vec<[Card; 3]>,
    only: bool,
}

pub(super) struct Session {
    group: Option<Focus>,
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
    pub fn new(ui: &Ui, group: Option<&Group>, report: &Report) -> Self {
        Self {
            group: group.map(|g| Focus {
                label: format!("{} only", g.title),
                boards: g.rows.iter().map(|&i| report.rows[i].flop.cards).collect(),
                only: false,
            }),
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
        let selected = self.group.as_ref().filter(|g| g.only);
        if let Some(group) = selected {
            let title = format!("Practice line   ·   {}", group.label);
            let bounds = rect(p.x, p.y - 18., 286., 36.);
            table::fit(ui, bounds, &title, 18., TEXT);
            readout(ui, bounds, "scope", || title.clone());
        } else {
            heading(ui, p, "Flop report  ›  Practice line", 21., TEXT);
        }
        if (button(ui, back, "Back to report", None) && ready) || key(Key::Escape) {
            return false;
        }
        let body = r.with_min_y(r.top() + 62.);
        let report = &set.batch().reports[index];
        let keys: Vec<_> = report.line.iter().map(String::as_str).collect();
        let source = set.line(&keys).and_then(|line| match selected {
            Some(group) => line.retain_boards(|f| group.boards.contains(&f.cards)),
            None => Ok(line),
        });
        match self.stage {
            Stage::Preview => {
                let area = sheet(ui, body, line, method);
                if let Some(group) = &mut self.group {
                    if group.choose(ui, area, first, ready) {
                        return true;
                    }
                } else {
                    let hint =
                        "To practice a group, choose Suits, Pairing or High card, then View.";
                    let row = area
                        .with_min_y(area.top() + 65.)
                        .with_max_y(area.top() + 105.);
                    label(ui, row.left_center(), hint, 16., MUTED);
                    readout(ui, row, "hint", || hint.into());
                }
                if let Some(n) = preview(ui, area, report, self.group.as_ref(), source, first)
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
                heading(ui, p + vec2(302., 0.), &progress, 16., MINT);
                for i in 0..self.size {
                    let color = if i < self.answered { MINT } else { LINE };
                    ui.painter().rect_filled(
                        rect(p.x + 427. + i as f32 * 23., p.y - 3., 19., 6.),
                        3,
                        color,
                    );
                }
                let moves = play::felt(ui, body, line, &deal.question, &progress);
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
                let area = sheet(ui, body, line, method);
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

fn sheet(ui: &Ui, r: Rect, line: &Line, method: &str) -> Rect {
    let card = Rect::from_center_size(r.center(), vec2(780., 424.));
    panel(ui, card);
    let area = card.shrink(32.);
    let title = format!("{}    ·    {}", line.actor, line.title);
    let header = area.with_max_y(area.top() + 38.);
    table::fit(
        ui,
        header.with_max_x(header.right() - 160.),
        &title,
        19.,
        MINT,
    );
    ui.painter().text(
        header.right_center(),
        Align2::RIGHT_CENTER,
        method,
        bold(15.),
        MUTED,
    );
    readout(ui, header, "line", || format!("{title}. {method}"));
    ui.painter()
        .hline(area.x_range(), area.top() + 53., Stroke::new(1., LINE));
    area
}

impl Focus {
    fn choose(&mut self, ui: &Ui, area: Rect, first: bool, ready: bool) -> bool {
        for (only, title) in [(false, "All eligible flops"), (true, self.label.as_str())] {
            let x = area.left() + if only { 190. } else { 0. };
            let tab = hit(ui, rect(x, area.top() + 65., 180., 42.), title);
            let active = self.only == only;
            let color = nav_tab(ui, &tab, title, active);
            ui.painter().text(
                tab.rect.center(),
                Align2::CENTER_CENTER,
                title,
                bold(16.),
                color,
            );
            if (first && active) || (ready && tab.clicked()) {
                tab.request_focus();
            }
            if ready && !active && tab.clicked() {
                self.only = only;
                ui.ctx().request_discard("Change practice boards");
                return true;
            }
        }
        false
    }
}

fn preview(
    ui: &Ui,
    area: Rect,
    report: &Report,
    group: Option<&Focus>,
    source: Result<drill::Line<'_>, Unavailable>,
    first: bool,
) -> Option<usize> {
    let selected = group.filter(|g| g.only);
    let at = |y| area.min + vec2(0., y);
    let mut omitted = [0; 6];
    let mut count = 0;
    for row in &report.rows {
        if selected.is_some_and(|g| !g.boards.contains(&row.flop.cards)) {
            continue;
        }
        count += 1;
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
        "All boards in this set reached the decision and met the target.".into()
    } else {
        format!("Excluded   {why}.")
    };
    let support = match source {
        Ok(l) => l.support(),
        Err(e) => {
            let reason = match e {
                Unavailable::Forced => "There’s only one legal move. Choose a different decision.",
                Unavailable::NoCompleteBoards if selected.is_some() && report.mean.is_some() => {
                    "No eligible flops in this group. Choose All eligible flops or try another line."
                }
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
            let title = if e == Unavailable::NoCompleteBoards {
                format!("Eligible boards   ·   0 of {count}")
            } else {
                "No practice on this line".into()
            };
            heading(ui, at(155.), &title, 24., GOLD);
            label(ui, at(195.), &exclusions, 15., MUTED);
            label(ui, at(245.), reason, 17., TEXT);
            readout(ui, area, "reason", || {
                format!("{title}. {exclusions} {reason}")
            });
            return None;
        }
    };
    let count = format!(
        "{} of {count} board{}   ·   {} board–hand pair{}",
        support.boards,
        if count == 1 { "" } else { "s" },
        support.hands,
        if support.hands == 1 { "" } else { "s" }
    );
    let weight = format!(
        "Reached weight   ·   {} of all deals",
        percent(support.reached_mass)
    );
    let how =
        "A flop’s share of draws is its chance × line reach divided by this set’s reached weight.";
    let hands = "Both ranges, earlier moves and blocked cards determine the hand you see.";
    let note = "Deals can repeat. This set stays out of Practice history.";
    heading(ui, at(137.), &count, 24., TEXT);
    label(ui, at(167.), &exclusions, 15., MUTED);
    heading(ui, at(205.), &weight, 17., MINT);
    label(ui, at(232.), how, 16., TEXT);
    label(ui, at(256.), hands, 16., TEXT);
    label(ui, at(349.), note, 15., MUTED);
    readout(ui, area, "pool", || {
        format!("{count}. {exclusions} {weight}. {how} {hands} {note}")
    });
    if primary(ui, at(286.), "5 deals", first && group.is_none()) {
        Some(5)
    } else if button(
        ui,
        rect(area.left() + 178., at(286.).y, 164., 44.),
        "10 deals",
        None,
    ) {
        Some(10)
    } else {
        None
    }
}
