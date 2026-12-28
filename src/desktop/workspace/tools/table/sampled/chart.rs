//! One public decision. Closing this panel drops its projection before the line can change.
mod hands;
mod prices;

use super::{super::play, Profile, Screen};
use crate::desktop::{fields, model, paint::*};
use chop_solver::equity::combo_cards;
use eframe::egui::*;
use wsolver::table::{
    Action,
    sampled::chart::{Chart, Options},
};

pub(super) struct Panel {
    screen: Screen<Chart>,
    tries: String,
    history: String,
    node: usize,
    seat: usize,
    class: usize,
    combo: usize,
    compare: usize,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

pub(super) fn key(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.top_modal_layer().is_none())
        && ui.input_mut(|i| i.focused && i.consume_key(Modifiers::NONE, key))
}

impl Panel {
    pub(super) fn new(profile: &Profile, node: usize) -> Self {
        let d = profile
            .report
            .decisions
            .iter()
            .find(|d| d.node == node)
            .unwrap();
        let hand = &d.hands[profile.selected[d.actor]];
        let mut history = String::new();
        let mut step = profile.tree.root();
        for &(seat, action) in &profile.line {
            let name = play::describe(
                action,
                step.bets()[seat],
                profile.game.stacks[seat] - profile.game.ante,
                *step.bets().iter().max().unwrap(),
            );
            if !history.is_empty() {
                history.push_str(" · ");
            }
            history.push_str(&format!("S{} {name}", seat + 1));
            step = step.play(seat, action).unwrap();
        }
        if history.is_empty() {
            history = "Start of hand   ·   Blinds and antes posted".into();
        }
        Self {
            history,
            node,
            seat: d.actor,
            screen: Screen::First,
            tries: "262144".into(),
            class: model::class_index(combo_cards(hand.combo as usize)),
            combo: 0,
            compare: 1,
        }
    }

    fn measure(&self, profile: &Profile) -> Screen<Chart> {
        if profile.report.accepted == 0 {
            return Screen::Error("No training deals. Go back and edit the ranges so every seat can hold distinct cards.".into());
        }
        let Ok(proposals @ 1..=20_000_000) = self.tries.trim().parse::<u32>() else {
            return Screen::Error("Enter a whole number of tries from 1 to 20 million.".into());
        };
        let tree = profile.tree.clone();
        let report = profile.report.clone();
        let node = self.node;
        Screen::launch(move |cancel| {
            let options = Options {
                // Reserve the entire permitted fit + test interval, even before Evaluate runs.
                skip: super::evaluation::MAX_TRIES.into(),
                proposals,
                ..Options::default()
            };
            report
                .chart(&tree, node, options, cancel)?
                .ok_or_else(|| "Stopped".into())
        })
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        profile: &Profile,
        row: Rect,
        area: Rect,
        gap: f32,
    ) -> bool {
        if matches!(self.screen, Screen::First) {
            self.screen = self.measure(profile);
        }
        if self.screen.running(
            ui,
            row,
            area,
            "Measuring hands…",
            "Trying every move on the same fresh deals",
        ) {
            return false;
        }
        if button(ui, row.with_max_x(row.left() + 132.), "Back to hand", None)
            || key(ui, Key::Escape)
        {
            ui.ctx().request_discard("Resume sampled hand");
            return true;
        }
        heading(
            ui,
            row.left_center() + vec2(150., 0.),
            format!("Seat {}   /   Hand chart", self.seat + 1),
            18.,
            TEXT,
        );
        label(
            ui,
            row.left_center() + vec2(366., 0.),
            "Check-down after preflop  ·  No rake",
            14.,
            MUTED,
        );
        label(
            ui,
            row.right_center() - vec2(352., 0.),
            "Fresh tries",
            14.,
            MUTED,
        );
        let field = rect(row.right() - 264., row.top(), 124., row.height());
        if fields::input(ui, field, "Fresh chart tries", &mut self.tries, false) {
            self.screen = Screen::Edited;
        }
        if button(
            ui,
            row.with_min_x(row.right() - 130.),
            "Measure",
            Some(MINT),
        ) {
            self.screen = self.measure(profile);
            ui.ctx().request_discard("Measure this decision");
            return false;
        }
        let Screen::Ready(chart) = &self.screen else {
            panel(ui, area);
            let note = match &self.screen {
                Screen::Error(msg) => msg.as_str(),
                _ => "Select Measure to price this decision using the new sample size.",
            };
            paragraph(ui, area.shrink(22.), note, GOLD);
            paragraph(
                ui,
                area.shrink(22.).translate(vec2(0., 64.)),
                "Chart deals are separate from training and evaluation. The same seed repeats the same sample. Reduce tries for large trees. Up to 4 workers and 128 MiB.",
                MUTED,
            );
            return false;
        };
        let grid = area.with_max_x(area.left() + area.width() * 0.47);
        let detail = area.with_min_x(grid.right() + gap);
        panel(ui, grid);
        panel(ui, detail);
        if let Some(new) = hands::grid(ui, grid.shrink(14.), chart, self.class, profile) {
            self.class = new;
            self.combo = 0;
        }
        let r = detail.shrink(16.);
        let line = rect(r.left(), r.top(), r.width() - 152., 20.);
        ui.put(
            line,
            Label::new(RichText::new(&self.history).size(13.).color(MUTED))
                .truncate()
                .halign(Align::Min),
        );
        let reach = if chart.interval.accepted > 0 {
            play::percent(
                chart.total.weight / f64::from(chart.interval.accepted),
                true,
            )
        } else {
            "—".into()
        };
        right(
            ui,
            r.right_top() + vec2(0., 10.),
            format!("Line reach  {reach}"),
            14.,
            BLUE,
        );
        let selected = hands::pick(
            ui,
            rect(r.left(), r.top() + 30., r.width(), 52.),
            chart,
            self.class,
            &mut self.combo,
        );
        prices::show(
            ui,
            r.with_min_y(r.top() + 92.),
            profile,
            chart,
            selected,
            &mut self.compare,
        );
        false
    }
}

fn color(c: &Chart, i: usize) -> Color32 {
    match c.actions[i] {
        Action::Fold => CORAL,
        Action::RaiseTo(_) => {
            let size = c.actions[..i]
                .iter()
                .filter(|a| matches!(a, Action::RaiseTo(_)))
                .count();
            [
                GOLD,
                BLUE,
                rgb(206, 159, 249),
                rgb(133, 216, 247),
                rgb(238, 149, 197),
            ][size]
        }
        _ => MINT,
    }
}
