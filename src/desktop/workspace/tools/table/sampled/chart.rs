//! One public decision. Closing this panel drops its projection before the line can change.
mod compare;
mod hands;
mod prices;
mod question;

use super::{super::play, Profile, Screen, defend::method};
use crate::desktop::{fields, model, paint::*};
use chop_solver::equity::combo_cards;
use eframe::egui::*;
use wsolver::table::{
    Action,
    sampled::chart::{Chart, Options},
};

pub(super) struct Panel {
    screen: Screen<Chart>,
    coverage: Option<(bool, String)>,
    question: Option<question::Question>,
    pub(super) ask: bool,
    tries: String,
    history: String,
    node: usize,
    seat: usize,
    class: usize,
    combo: usize,
    compare: usize,
}

fn available(count: usize, share: f64) -> String {
    let label = if count == 1 { "hand" } else { "hands" };
    format!(
        "{count} {label}   ·   {} of reach",
        play::percent(share, true)
    )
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
        if profile.example == super::Example::BigBlind {
            history = format!(
                "3 folds · BTN 2.5 bb · SB folds · {}",
                method(profile.report.shares_suits())
            );
        } else if history.is_empty() {
            history = "Start of hand   ·   Blinds and antes posted".into();
        }
        Self {
            history,
            node,
            seat: d.actor,
            screen: Screen::First,
            coverage: None,
            question: None,
            ask: false,
            tries: if profile.example == super::Example::BigBlind {
                "1048576"
            } else {
                "262144"
            }
            .into(),
            class: model::class_index(combo_cards(hand.combo as usize)),
            combo: 0,
            compare: 1,
        }
    }

    pub(super) fn can_ask(&self) -> bool {
        matches!(self.screen, Screen::Ready(_))
            && self.coverage.as_ref().is_some_and(|(any, _)| *any)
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
        let blind = profile.example == super::Example::BigBlind;
        if blind && let Screen::Ready(c) = &self.screen {
            self.coverage.get_or_insert_with(|| match c.calls() {
                Some(p) if p.count() == c.combos.len() => {
                    (true, format!("All {} hands   ·   100% of reach", p.count()))
                }
                Some(p) => (true, available(p.count(), p.share())),
                None => (false, "No hands meet sample limits".into()),
            });
            if std::mem::take(&mut self.ask) {
                self.question = question::Question::draw(c, true, profile.report.shares_suits());
            }
            if let Some(q) = &mut self.question {
                if q.show(ui, c, f64::from(profile.game.big_blind), row, area, gap) {
                    let lesson = q.lesson;
                    self.question = None;
                    return lesson;
                }
                return false;
            }
        } else {
            self.ask = false;
            self.question = None;
        }
        let back = if blind {
            "Back to lesson"
        } else {
            "Back to hand"
        };
        if button(ui, row.with_max_x(row.left() + 132.), back, None) || key(ui, Key::Escape) {
            ui.ctx().request_discard("Resume sampled hand");
            return true;
        }
        if self.can_ask()
            && let Screen::Ready(c) = &self.screen
        {
            if button(
                ui,
                row.with_min_x(row.left() + 144.)
                    .with_max_x(row.left() + 310.),
                "Try a hand",
                Some(MINT),
            ) {
                self.question = question::Question::draw(c, false, profile.report.shares_suits());
                ui.ctx().request_discard("Practice at this decision");
                return false;
            }
        } else {
            heading(
                ui,
                row.left_center() + vec2(150., 0.),
                if blind {
                    "Big blind   /   Chart".into()
                } else {
                    format!("Seat {}   /   Hand chart", self.seat + 1)
                },
                18.,
                TEXT,
            );
        }
        if fields::input(
            ui,
            rect(row.right() - 264., row.top(), 124., row.height()),
            "Fresh chart tries",
            &mut self.tries,
            false,
        ) {
            self.screen = Screen::Edited;
            self.coverage = None;
        }
        let note = self
            .coverage
            .as_ref()
            .map_or("Check-down after preflop  ·  No rake", |(_, note)| {
                note.as_str()
            });
        let scope = row
            .with_min_x(row.left() + 341.)
            .with_max_x(row.right() - 360.);
        label(ui, scope.left_center(), note, 14., MUTED);
        if blind {
            readout(ui, scope, "sampled hand support", || {
                format!("{}. {}", method(profile.report.shares_suits()), note)
            });
            ui.interact(
                scope,
                ui.make_persistent_id("reach details"),
                Sense::hover(),
            )
            .on_hover_text(concat!(
                "Hands with training reach, 30 training deals with opponent reach, ",
                "30 effective fresh deals and no fallback. The percentage is ",
                "their share of the measured line."
            ));
        }
        label(
            ui,
            row.right_center() - vec2(352., 0.),
            "Fresh tries",
            14.,
            MUTED,
        );
        if button(
            ui,
            row.with_min_x(row.right() - 130.),
            "Measure",
            Some(MINT),
        ) {
            self.screen = self.measure(profile);
            self.coverage = None;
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
