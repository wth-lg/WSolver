//! A guided entrance to the six-handed late position preset.
mod chart;
mod check;
mod compare;
mod drill;
mod flop;
pub(super) use flop::cards::{Draft as CardDraft, Edit as CardEdit};
mod setup;
mod spots;
use spots::Spot;

pub(super) fn big_blind(ui: &Ui, r: Rect) {
    setup::scene(ui, r, 2, None, false);
}

use super::Screen;
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::{Arc, atomic::AtomicBool};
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
    layer: compare::Layer,
    pair: Option<[usize; 2]>,
    policy: Arc<Profile>,
    check: Screen<late::evaluate::Evaluation>,
    prices: Arc<Prices>,
    practice: Screen<drill::Round>,
    flop: Screen<flop::Play>,
    past: Vec<flop::Play>,
    editor: Option<flop::Editor>,
    selected: usize,
    spots: Vec<Spot>,
    node: usize,
}

impl Study {
    fn solve(cancel: &AtomicBool, seat: usize) -> Result<Self, String> {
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
        let node = Self::shortcut(&policy, seat);
        Ok(Self {
            spots: Spot::list(&policy),
            node,
            layer: compare::Layer::default(),
            pair: None,
            policy: Arc::new(policy),
            check: Screen::First,
            prices: Arc::new(prices),
            practice: Screen::First,
            flop: Screen::First,
            past: Vec::new(),
            editor: None,
            selected: 13,
        })
    }

    fn shortcut(policy: &Profile, seat: usize) -> usize {
        let line = [(3, Action::RaiseTo(10)), (4, Action::Fold)];
        policy.tree().replay(&line[..seat]).unwrap().index()
    }
}

impl Drop for Study {
    fn drop(&mut self) {
        self.check.stop();
        self.practice.stop();
        self.flop.stop();
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Chart,
    Setup,
    Overview,
    PracticeMap,
    Check,
    Compare,
    Answer {
        node: usize,
        selected: usize,
    },
    Drill,
    Flop,
}

fn can_focus(ui: &Ui) -> bool {
    ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && !ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
}

#[derive(Default)]
pub(super) struct Lesson {
    pub focus: bool,
    seat: usize,
    result: Screen<Study>,
    page: Page,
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
        if self.page == Page::Drill
            && let Screen::Ready(study) = &mut self.result
        {
            let page = Page::Answer {
                node: study.node,
                selected: study.selected,
            };
            if study.answer_link(ui, row, false) {
                self.page = page;
                self.focus = true;
                ui.ctx().request_discard("Compare the practice answer");
            } else if study.drill(ui, row, area, gap, &mut self.focus) {
                self.page = Page::Chart;
                self.focus = true;
                ui.ctx().request_discard("Leave practice");
            }
            return;
        }
        if let Page::Answer { node, selected } = self.page
            && let Screen::Ready(study) = &mut self.result
        {
            if study.compare(ui, row, area, gap, &mut self.focus, "Back to hand") {
                study.node = node;
                study.selected = selected;
                self.page = Page::Drill;
                self.focus = true;
                ui.ctx().request_discard("Return to feedback");
            } else if study.answer_link(ui, row, true) {
                self.focus = true;
                ui.ctx().request_discard("Restore the practice comparison");
            }
            return;
        }
        if self.page == Page::Compare
            && let Screen::Ready(study) = &mut self.result
        {
            if study.compare(ui, row, area, gap, &mut self.focus, "Back to chart") {
                self.page = Page::Chart;
                self.focus = true;
                ui.ctx().request_discard("Return to the selected hand");
            } else if study.try_spot(ui, row) {
                self.page = Page::Drill;
                self.focus = true;
                ui.ctx().request_discard("Practice this decision");
            }
            return;
        }
        if self.page == Page::Check
            && let Screen::Ready(study) = &mut self.result
        {
            if study.show_check(ui, row, area, gap, &mut self.focus) {
                self.page = Page::Chart;
                self.focus = true;
                ui.ctx().request_discard("End strategy review");
            }
            return;
        }
        if self.page == Page::Flop
            && let Screen::Ready(study) = &mut self.result
        {
            if study.show_flop(ui, row, area, gap, &mut self.focus) {
                study.flop.stop();
                study.flop = Screen::First;
                study.past.clear();
                self.page = Page::Chart;
                self.focus = true;
                ui.ctx().request_discard("Return to the preflop chart");
            }
            return;
        }
        let intro = self.page == Page::Setup || !ready;
        let focus = self.focus && can_focus(ui);
        if focus {
            self.focus = false;
        }
        if intro {
            heading(ui, row.left_center(), "Choose a seat", 18., TEXT);
        } else if let Screen::Ready(study) = &mut self.result {
            if matches!(self.page, Page::Overview | Page::PracticeMap) {
                let next = study.directory(ui, row, area, gap, focus, self.page);
                if self.page != next {
                    self.page = next;
                    self.focus = true;
                    ui.ctx()
                        .request_discard("Open a decision or practice round");
                } else if self.page == Page::PracticeMap
                    && matches!(study.practice, Screen::Running(_))
                {
                    self.focus = true;
                }
                return;
            }
            if button(ui, row.with_max_x(row.left() + 134.), "All 14 spots", None) {
                self.page = Page::Overview;
                self.focus = true;
                ui.ctx().request_discard("List decisions");
                return;
            }
        }
        for (i, &name) in SEATS.iter().enumerate() {
            let width = if intro || row.width() > 1110. {
                112.
            } else {
                96.
            };
            let b = rect(
                row.left() + 145. + i as f32 * (width + 6.),
                row.top(),
                width,
                row.height(),
            );
            if focus && intro && i == self.seat {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
            }
            let selected = match &self.result {
                Screen::Ready(study) if !intro => study.node == Study::shortcut(&study.policy, i),
                _ => i == self.seat,
            };
            if button(ui, b, name, selected.then_some(BLUE)) {
                self.seat = i;
                if !intro && let Screen::Ready(study) = &mut self.result {
                    study.node = Study::shortcut(&study.policy, i);
                    self.focus = true;
                }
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
                self.page = Page::Chart;
                self.focus = true;
                let seat = self.seat;
                if let Screen::Ready(study) = &mut self.result {
                    if study.current().seat != seat {
                        study.node = Study::shortcut(&study.policy, seat);
                    }
                } else {
                    self.result = Screen::launch(move |flag| Study::solve(flag, seat));
                }
                ui.ctx().request_discard("Open the button and blinds chart");
            }
        } else if let Screen::Ready(study) = &mut self.result {
            if button(ui, row.with_min_x(row.right() - 132.), "How it works", None) {
                self.page = Page::Setup;
                self.seat = study.current().seat;
                self.focus = true;
                ui.ctx().request_discard("Show the six-seat table");
                return;
            }
            let spot = study.current();
            let chart = study.prices.chart(spot.node).unwrap();
            let reach = chart::rate(chart.total.weight / f64::from(chart.total.dealt));
            let context = format!("Pot {} bb   ·   {reach} of deals", spot.pot);
            let pos = row.right_center() - vec2(296., 0.);
            right(ui, pos, &context, 15., MUTED);
            readout(
                ui,
                rect(pos.x - 215., row.top(), 215., row.height()),
                "pot",
                || context.clone(),
            );
            let mut selected = study.selected;
            let next = chart::show(ui, area, gap, chart, spot, &mut selected, focus);
            study.selected = selected;
            if button(
                ui,
                rect(row.right() - 274., row.top(), 134., row.height()),
                "Check strategy",
                None,
            ) {
                self.page = Page::Check;
                study.start_check();
                self.focus = true;
                ui.ctx().request_discard("Check the strategy on new deals");
            } else if button(
                ui,
                rect(area.right() - 144., area.top() + 51., 125., 32.),
                "Compare runs",
                None,
            ) {
                study.start_drill();
                study.layer = compare::Layer::default();
                study.pair = None;
                self.page = Page::Compare;
                self.focus = true;
                ui.ctx().request_discard("Compare two runs");
            } else if button(
                ui,
                rect(area.right() - 144., area.top() + 12., 125., 33.),
                match &study.practice {
                    Screen::Ready(r) if r.mixed.drill.current().is_none() => "Drill results",
                    Screen::Ready(r) if r.mixed.started => "Resume drill",
                    _ => "Try 6 hands",
                },
                Some(MINT),
            ) {
                study.start_drill();
                if let Screen::Ready(r) = &mut study.practice {
                    r.active = None;
                }
                self.page = Page::Drill;
                self.focus = true;
                ui.ctx().request_discard("Start practice");
            } else if let Some(node) = next {
                if study.policy.tree().node(node).unwrap().street()
                    == wsolver::table::streets::Street::Flop
                {
                    study.start_flop(node);
                    self.page = Page::Flop;
                } else {
                    study.node = node;
                }
                self.focus = true;
                ui.ctx().request_discard("Follow public action");
            }
        }
    }
}
