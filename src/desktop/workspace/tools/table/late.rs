//! A guided entrance to the six-handed late position preset.
mod chart;
mod setup;

use super::Screen;
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action,
    late::{
        self, Profile,
        chart::{Chart, Prices},
    },
};

const SEATS: [&str; 3] = ["Button", "Small blind", "Big blind"];
const LINES: [&str; 3] = [
    "Three folds to you",
    "Button opens to 2.5 bb",
    "Button opens to 2.5 bb   ·   Small blind folds",
];

struct Study {
    policy: Profile,
    prices: Prices,
    selected: usize,
}

impl Study {
    fn solve(cancel: &AtomicBool) -> Result<Self, String> {
        let policy = late::train(
            late::Options {
                batches: 1024,
                batch_size: 1024,
                ..Default::default()
            },
            cancel,
        )?
        .ok_or("Training stopped.")?;
        let check = late::evaluate::RECOMMENDED;
        let prices = policy
            .prices(
                late::chart::Options {
                    skip: u64::from(check.fit) + u64::from(check.test),
                    proposals: 524_288,
                    ..Default::default()
                },
                cancel,
            )?
            .ok_or("Pricing stopped.")?;
        Ok(Self {
            policy,
            prices,
            selected: 13,
        })
    }

    fn node(&self, seat: usize) -> usize {
        let line = [(3, Action::RaiseTo(10)), (4, Action::Fold)];
        self.policy.tree().replay(&line[..seat]).unwrap().index()
    }
}

#[derive(Default)]
pub(super) struct Lesson {
    pub focus: bool,
    seat: usize,
    result: Screen<Study>,
    setup: bool,
}

impl Drop for Lesson {
    fn drop(&mut self) {
        self.result.stop();
    }
}

impl Lesson {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32) {
        let row = r.with_max_y(r.top() + 36.);
        let area = r.with_min_y(row.bottom() + gap);
        if self.result.running(
            ui,
            row,
            area,
            "Training the button and blinds…",
            "Learning from 1,048,576 deals and pricing moves on 524,288 fresh deals",
        ) {
            self.focus = true;
            return;
        }
        let ready = matches!(self.result, Screen::Ready(_));
        let intro = self.setup || !ready;
        let focus = self.focus
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space));
        if focus {
            self.focus = false;
        }
        heading(
            ui,
            row.left_center(),
            if intro { "Choose a seat" } else { "View as" },
            18.,
            TEXT,
        );
        for (i, &name) in SEATS.iter().enumerate() {
            let b = rect(
                row.left() + 153. + i as f32 * 118.,
                row.top(),
                112.,
                row.height(),
            );
            if focus && intro && i == self.seat {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
            }
            if button(ui, b, name, (i == self.seat).then_some(BLUE)) {
                self.seat = i;
                ui.ctx().request_discard("Selected seat");
            }
        }
        if intro {
            right(
                ui,
                row.right_center(),
                "Six-handed cash   ·   100 big blinds each",
                15.,
                MUTED,
            );
            let error = match &self.result {
                Screen::Error(e) if e.starts_with("Stopped.") => {
                    Some("Stopped. You can train again from any seat.")
                }
                Screen::Error(e) => Some(e.as_str()),
                _ => None,
            };
            if setup::start(ui, area, gap, &mut self.seat, ready, error) {
                self.setup = false;
                self.focus = true;
                if !ready {
                    self.result = Screen::launch(Study::solve);
                }
                ui.ctx().request_discard("Open the button and blinds chart");
            }
        } else if let Screen::Ready(study) = &mut self.result {
            if button(ui, row.with_min_x(row.right() - 132.), "How it works", None) {
                self.setup = true;
                self.focus = true;
                ui.ctx().request_discard("Show the six-seat table");
                return;
            }
            let node = study.node(self.seat);
            let chart = study.prices.chart(node).unwrap();
            let pot = study
                .policy
                .tree()
                .node(node)
                .unwrap()
                .committed()
                .iter()
                .sum::<u32>() as f64
                / 4.;
            let reach = chart.total.weight / f64::from(chart.total.dealt);
            let context = format!(
                "Pot {pot} bb   ·   {:.1}% of deals reach this spot",
                100. * reach
            );
            let pos = row.right_center() - vec2(157., 0.);
            right(ui, pos, &context, 15., MUTED);
            readout(
                ui,
                rect(pos.x - 303., row.top(), 303., row.height()),
                "pot",
                || context.clone(),
            );
            chart::show(ui, area, gap, chart, &mut study.selected, focus);
        }
    }
}
