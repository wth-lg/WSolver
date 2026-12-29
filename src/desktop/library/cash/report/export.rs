//! The clipboard is populated only on an explicit click. All labels, keys and
//! cards originate in the fixed Ready cash games, never in editable Study text.
use super::super::practice::repeating;
use super::{Comparison, Family, values};
use crate::desktop::paint::*;
use chop_solver::cards::card_name;
use eframe::egui::*;
use std::time::Duration;
use wsolver::reports::flops::strategy::{Report, Status};

const COPY: &str = "Copy table";
const HEADER: [&str; 24] = [
    "flop",
    "actor",
    "bet_size_bb",
    "action_1",
    "frequency_1",
    "action_2",
    "frequency_2",
    "ev_from_flop_bb",
    "weight",
    "weighting",
    "flop_probability",
    "reach_given_flop",
    "joint_probability",
    "pot_bb",
    "start_stack_bb",
    "preflop",
    "range_source",
    "flop_line",
    "filter",
    "filter_probability",
    "covered_fraction",
    "status",
    "rounds",
    "gap_pct_of_pot",
];

impl Comparison {
    pub(super) fn copy(&mut self, ui: &mut Ui, r: Rect, report: &Report) {
        let now = ui.input(|i| i.time);
        let copied = now < self.copied_until;
        let label = if copied { "Table copied" } else { COPY };
        let b = keyed_button(ui, r, label, copied.then_some(MINT), COPY);
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let b = b.on_hover_text(
            "Copy these rows for a spreadsheet. Probabilities and weights run from 0 to 1.",
        );
        if b.clicked() && !repeating(ui) {
            ui.ctx().copy_text(self.table(report));
            self.copied_until = now + 1.6;
            ui.ctx().request_repaint();
            ui.ctx().request_repaint_after(Duration::from_millis(1650));
        }
    }

    fn table(&self, r: &Report) -> String {
        let mut output = HEADER.join("\t");
        let (blind, preflop, source, stack) = match self.family {
            Some(Family::BigBlind) => (
                "BB",
                "BTN opens to 2.5, SB folds, BB calls 1.5",
                "Assumed ranges",
                100,
            ),
            Some(Family::SmallBlind) => (
                "SB",
                "BTN opens to 2.5, SB raises to 9, BB folds, BTN calls 6.5",
                "Assumed ranges",
                100,
            ),
            None if self.pot == 5. => (
                "BB",
                "BTN raises to 2.5, BB calls",
                "HU20 checkdown chart",
                20,
            ),
            None => ("BB", "BTN limps, BB checks", "HU20 checkdown chart", 20),
        };
        let seat = if r.player == 1 { "BTN" } else { blind };
        let line = if r.line.is_empty() {
            "start".to_owned()
        } else {
            r.line.join(" / ")
        };
        let mode = if self.order.equal {
            "equal"
        } else {
            "by reach"
        };
        let filter = self.filters.label();
        let chance = self.filters.scope.chance;
        let n = r.rows.iter().filter_map(values).count();
        let number = |x: Option<f64>| x.map(|v| v.to_string()).unwrap_or_default();
        let coverage = number((chance > 0.).then(|| r.covered_mass / chance));
        for row in &r.rows {
            let cards = self.board(row.flop.cards).cards.map(card_name).join(" ");
            let prob = row.flop.probability;
            let joint = row.line_probability.map(|p| p * prob);
            let measured = row.measurement.as_ref();
            let strategy = if let Status::Complete(s) = &row.status {
                Some(s)
            } else {
                None
            };
            let status = match row.status {
                Status::Complete(_) => "measured",
                Status::Blocked => "blocked",
                Status::Unreached => "unreached",
                Status::MissingEv => "missing EV",
                Status::MissedTarget => "missed target",
                Status::Expired => "expired",
                Status::Cancelled => "cancelled",
                Status::Failed(_) => "failed",
            };
            let weight = strategy
                .and(joint)
                .map(|q| self.order.weight(n, q / r.reached_mass));
            let row: [String; HEADER.len()] = [
                cards,
                seat.into(),
                (self.pot / 2.).to_string(),
                r.actions[0].0.clone(),
                number(strategy.map(|s| s.frequencies[0])),
                r.actions[1].0.clone(),
                number(strategy.map(|s| s.frequencies[1])),
                number(strategy.map(|s| s.ev)),
                number(weight),
                mode.into(),
                prob.to_string(),
                number(row.line_probability),
                number(joint),
                self.pot.to_string(),
                stack.to_string(),
                preflop.into(),
                source.into(),
                line.clone(),
                filter.clone(),
                chance.to_string(),
                coverage.clone(),
                status.into(),
                measured
                    .map(|m| m.iterations.to_string())
                    .unwrap_or_default(),
                number(measured.map(|m| m.gap_pct)),
            ];
            output.push('\n');
            output.push_str(&row.join("\t"));
        }
        output
    }
}
