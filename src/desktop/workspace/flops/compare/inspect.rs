//! One physical board from the retained batch. Only a deliberate handoff starts Study.
mod draft;
use super::{Data, Line, Results, SEAT, move_name, percent, table};
use crate::desktop::{
    model::{Setup, chips, schedule_name},
    paint::*,
};
use chop_solver::cards::card_name;
use eframe::egui::*;
use std::ops::ControlFlow;
use wsolver::{
    Stop,
    navigation::Method,
    postflop::sharing::Mode,
    reports::flops::strategy::{Report, Row, Status},
};

pub(super) struct Inspector {
    index: usize,
    pub(super) origin: Id,
    focus: bool,
    draft: Option<draft::Draft>,
}

impl Inspector {
    pub fn new(index: usize, origin: Id) -> Self {
        Self {
            index,
            origin,
            focus: true,
            draft: None,
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        data: &Data,
        results: &Results,
        decision: usize,
        line: &Line,
        busy: bool,
    ) -> ControlFlow<Option<Setup>> {
        let batch = results.set.batch();
        let report = &batch.reports[decision];
        let row = &report.rows[self.index];
        let frame = Frame::new().inner_margin(24).corner_radius(16).fill(PANEL);
        let modal = Modal::new(self.origin.with("inspect")).frame(frame);
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let setup = || {
            let mut setup = data.setup.clone();
            setup.board = row.flop.cards.map(card_name).join(" ");
            setup.line = report.line.clone();
            setup
        };
        let modal = modal.show(ctx, |ui| {
            ui.set_width(728.);
            ui.spacing_mut().item_spacing = vec2(12., 10.);
            self.context(ui, report, line);
            ui.separator();
            if let Some(draft) = &mut self.draft {
                return ui
                    .push_id("copy", |ui| draft.show(ui, &data.tree, busy))
                    .inner;
            }
            strategy(ui, row, line);
            weights(ui, report, row);
            ui.separator();
            measured(ui, data, row, batch.runs[self.index].method);
            ui.add_space(2.);
            let can_open = row.measurement.is_some() && !busy;
            let note = if row.measurement.is_none() {
                "Only measured boards can open in Study."
            } else if busy {
                "Study is busy. Finish the current solve before opening this flop."
            } else {
                "Opening this flop starts a new solve and replaces your Study. This report stays here."
            };
            ui.label(RichText::new(note).color(GOLD).size(14.));
            ui.horizontal(|ui| {
                let back = ui.add_sized([152., 38.], Button::new("Back to report"));
                if self.focus {
                    back.request_focus();
                    self.focus = false;
                }
                if back.clicked() {
                    ui.close();
                }
                if can_open {
                    if ui
                        .add_sized([154., 38.], Button::new("Open in Study"))
                        .clicked()
                    {
                        return Some(setup());
                    }
                    let edit = Button::new(RichText::new("Edit & re-solve…").color(INK)).fill(MINT);
                    if ui.add_sized([174., 38.], edit).clicked() {
                        self.draft = Some(draft::Draft::new(setup()));
                        ui.ctx().request_discard("Edit a flop copy");
                    }
                }
                None
            })
            .inner
        });
        if escape || modal.should_close() {
            if self.draft.take().is_some() {
                self.focus = true;
                ctx.request_discard("Discard flop draft");
                return ControlFlow::Continue(());
            }
            return ControlFlow::Break(None);
        }
        if modal.inner.is_some() {
            return ControlFlow::Break(modal.inner);
        }
        ControlFlow::Continue(())
    }

    fn context(&self, ui: &mut Ui, report: &Report, line: &Line) {
        let cards = report.rows[self.index].flop.cards;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(144., 62.), Sense::hover());
            for (i, c) in cards.into_iter().enumerate() {
                card(ui, rect(r.left() + i as f32 * 49., r.top(), 43., 62.), c);
            }
            readout(ui, r, "flop", || format!("Flop {}", card_names(&cards)));
            ui.vertical(|ui| {
                ui.label(RichText::new(&line.actor).size(22.).strong().color(TEXT));
                ui.label(RichText::new(&line.title).color(MINT).size(16.));
            });
        });
        ui.label(RichText::new(&line.receipt).size(16.).color(TEXT));
    }
}

fn strategy(ui: &mut Ui, row: &Row, line: &Line) {
    let mix = match &row.status {
        Status::Complete(s) => {
            ui.label(
                RichText::new(format!(
                    "Range EV   {} bb   ·   Net from flop start, including chips already paid",
                    table::value(s.ev)
                ))
                .size(17.)
                .color(TEXT),
            );
            Some(s)
        }
        status => {
            let reason = table::missing(status, row.measurement.as_ref().map(|m| m.stopped));
            ui.label(
                RichText::new(format!("{reason}  ·  Model actions only. No mix or EV."))
                    .color(GOLD)
                    .size(16.),
            );
            None
        }
    };
    ui.columns(line.actions.len(), |columns| {
        for (i, a) in line.actions.iter().enumerate() {
            let col = &mut columns[i];
            let narrow = col.available_width() < 160.;
            Frame::new()
                .fill(WELL)
                .inner_margin(if narrow { 8 } else { 12 })
                .corner_radius(8)
                .show(col, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(&a.name).color(a.color).size(15.).strong());
                    ui.label(
                        RichText::new(&a.payment)
                            .size(if narrow { 12. } else { 14. })
                            .color(MUTED),
                    );
                    if let Some(s) = mix {
                        ui.label(
                            RichText::new(table::frequency(s.frequencies[i]))
                                .color(TEXT)
                                .size(if narrow { 15. } else { 20. })
                                .strong(),
                        );
                    }
                });
        }
    });
}

fn weights(ui: &mut Ui, report: &Report, row: &Row) {
    let chance = row.flop.probability;
    let reach = row.line_probability;
    let joint = reach.map(|p| chance * p);
    let weight = if matches!(row.status, Status::Complete(_)) && report.reached_mass > 0. {
        joint.map(|p| p / report.reached_mass)
    } else {
        None
    };
    ui.columns(3, |cols| {
        for (col, (title, number, hint)) in cols.iter_mut().zip([
            ("Flop chance", Some(chance), "of all deals"),
            ("Line reach", reach, "of deals on this flop"),
            ("Chance × reach", joint, "of all deals"),
        ]) {
            col.label(RichText::new(title).size(14.).color(MUTED));
            col.label(
                RichText::new(number.map_or_else(|| "Unavailable".into(), percent))
                    .size(17.)
                    .color(TEXT)
                    .strong(),
            );
            col.label(RichText::new(hint).size(13.).color(MUTED));
        }
    });
    if let Some(p) = weight {
        ui.label(
            RichText::new(format!(
                "This board supplies {} of the weighted mix   ·   Reached weight {} of all deals",
                percent(p),
                percent(report.reached_mass)
            ))
            .size(15.)
            .color(MINT),
        );
    } else {
        ui.colored_label(GOLD, "Excluded from the weighted mix and Practice.");
    }
}

fn measured(ui: &mut Ui, data: &Data, row: &Row, actual: Option<Method>) {
    let target = chips(data.tree.spot().target_exploitability);
    let status = if let Some(m) = &row.measurement {
        let stop = match m.stopped {
            Stop::Target if matches!(row.status, Status::MissedTarget) => "Target missed",
            Stop::Target => "Target met",
            Stop::Iterations => "Iteration limit",
            Stop::Deadline => "Time limit",
        };
        format!(
            "{stop}   ·   Gap {} of starting pot   ·   Target {target}%   ·   Iteration {}",
            table::gap(m.gap_pct),
            m.iterations
        )
    } else {
        format!("No measurement   ·   Target {target}% of starting pot")
    };
    ui.label(RichText::new(status).size(15.).color(TEXT));
    let sharing = if data.setup.limits.isomorphism {
        "share suits when possible"
    } else {
        "no sharing"
    };
    let used = used_method(&data.method, actual);
    ui.label(
        RichText::new(format!(
            "Requested {} · {sharing}     /     Used {used}",
            data.method
        ))
        .color(MUTED)
        .size(14.),
    );
}

pub(super) fn used_method(native: &str, actual: Option<Method>) -> String {
    match actual {
        None => "Unavailable".into(),
        Some(Method::Native) => native.to_owned(),
        Some(Method::Compact(info)) => {
            let storage = if info.storage == Mode::Suits {
                "shared suits"
            } else {
                "no sharing"
            };
            format!("Compact {} · {storage}", schedule_name(info.schedule))
        }
    }
}
