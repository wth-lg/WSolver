//! A blind, ungraded exercise owned by one ordinary Practice deal.
mod entry;
mod receipt;
mod score;

use super::*;
use score::{FULL, Score, percent};

pub(super) struct Exercise {
    fields: Vec<String>,
    score: Option<Score>,
    seen: bool,
    focus: bool,
}

impl Exercise {
    pub(super) fn new(node: &Decision) -> Self {
        Self {
            fields: vec![String::new(); node.actions.len()],
            score: None,
            seen: false,
            focus: true,
        }
    }
}

impl Practice {
    pub(super) fn show_forecast(
        &mut self,
        ui: &mut Ui,
        main: Rect,
        study: &Study,
        index: usize,
    ) -> bool {
        let Some(deal) = &mut self.deal else {
            return false;
        };
        let Some(exercise) = &mut deal.forecast else {
            return false;
        };
        let node = &study.decisions[index];
        let hand = &node.hands[deal.hand];
        let id = deal.id;
        panel(ui, main);
        let inner = main.shrink(20.);
        let r = Rect::from_center_size(inner.center(), inner.size().min(vec2(1080., 610.)));
        heading(ui, r.min + vec2(0., 18.), "Forecast mix", 23., TEXT);
        let note = if exercise.seen {
            "No grades or History. Leaving deals a fresh hand."
        } else {
            "For practice only. No grades or History."
        };
        label(ui, r.min + vec2(176., 18.), note, 14., MUTED);
        let back = rect(r.right() - 157., r.top(), 157., 36.);
        if control_button(ui, back, "Back to Practice", None, id)
            || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            if exercise.seen {
                self.next(node);
            } else {
                deal.forecast = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id((id, "Forecast mix"))));
            }
            ui.ctx().request_discard("Return to ordinary Practice");
            return true;
        }
        ui.painter()
            .hline(r.x_range(), r.top() + 49., Stroke::new(1., LINE));
        let left = rect(r.left(), r.top() + 68., r.width() * 0.48, r.height() - 68.);
        let right = r.with_min_x(left.right() + 20.).with_min_y(left.top());
        // Leave room for the dealer button beside the lower seat.
        let felt = left
            .with_min_x(left.left() + 32.)
            .with_max_y(left.top() + left.width() * 0.67);
        table::show(ui, felt, study, index, hand, "");
        announce(ui, felt, ("forecast hand", id), || {
            format!(
                "Forecast mix. {note} {}",
                super::super::table::situation(&study.board, node, &hand.cards)
            )
        });
        let method = match study.solved.method() {
            wsolver::navigation::Method::Native => "Native".into(),
            wsolver::navigation::Method::Compact(info) => format!(
                "Compact {}",
                crate::desktop::model::schedule_name(info.schedule)
            ),
        };
        let mut guide = left.with_min_y(felt.bottom() + 22.).shrink2(vec2(10., 0.));
        let rules = betting::rules(study, index);
        if !rules.is_empty() {
            let row = guide.with_max_y(guide.top() + 24.);
            ui.painter().text(
                row.left_center(),
                Align2::LEFT_CENTER,
                &rules,
                fit(ui, &rules, 15., row.width()),
                TEXT,
            );
            readout(ui, row, "forecast betting", || rules.clone());
            guide.set_top(row.bottom() + 4.);
        }
        let source = format!(
            "{method}   ·   Round {}   ·   Chip EV in big blinds",
            study.iterations
        );
        heading(ui, guide.min + vec2(0., 10.), &source, 16., TEXT);
        let help = if exercise.score.is_some() {
            "EV is the net payoff from the start of this spot. Both players follow the measured strategy afterward. The most frequent move can have a lower EV."
        } else {
            "Imagine facing this decision 100 times with these exact cards. How often would you play each move?"
        };
        paragraph(ui, guide.with_min_y(guide.top() + 32.), help, MUTED);
        readout(ui, guide, "forecast guide", || format!("{source}. {help}"));

        if let Some(reason) = score::unavailable(study, node, hand) {
            heading(
                ui,
                right.min + vec2(0., 32.),
                "Forecast unavailable",
                21.,
                GOLD,
            );
            paragraph(ui, right.with_min_y(right.top() + 60.), reason, TEXT);
            announce(ui, right, "forecast unavailable", || {
                format!("Forecast unavailable. {reason}")
            });
        } else if let Some(score) = &exercise.score {
            score.show(ui, right, node, hand, id);
            let retry = rect(right.left(), right.bottom() - 40., 142., 40.);
            let next = rect(right.right() - 160., retry.top(), 160., 40.);
            if control_button(ui, retry, "Retry mix", None, id) {
                exercise.reset(ui);
            } else if control_button(ui, next, "Next forecast", Some(MINT), id) {
                self.next(node);
                if let Some(next) = &mut self.deal {
                    next.forecast = Some(Box::new(Exercise::new(node)));
                }
                ui.ctx().request_discard("New forecast");
            }
        } else {
            exercise.edit(ui, right, node, hand, id);
        }
        true
    }
}
