mod decision;
mod finish;
mod flop;
mod grid;
mod practice;
mod solve;

use super::table;
use crate::desktop::{model::Setup, paint::*};
use eframe::egui::*;
use solve::{Book, Library, Page, STACKS};
use wsolver::table::Action;

#[derive(Default)]
pub(super) struct Charts {
    library: Library,
    flop: flop::Panel,
    drill: Option<practice::Drill>,
    stack: Option<usize>,
    line: Vec<(Action, usize)>,
    hand: usize,
    pub focus: bool,
    pub(super) visit: Option<table::ChartVisit>,
}

const LESSON: &str = "Blinds to flop";
const RETURN: &str = "Back to chart";
const RULES: &str =
    "Equal stacks  ·  All starting hands  ·  No rake  ·  All boards run out without later bets";
const SEAT: [&str; 2] = ["Button", "Big blind"];

impl Charts {
    pub(super) fn show_lesson(
        &mut self,
        ui: &mut Ui,
        strip: Rect,
        body: Rect,
        gap: f32,
        table: &mut table::Table,
    ) -> bool {
        let (Some(visit), Some(stack)) = (&mut self.visit, self.stack) else {
            return false;
        };
        let back = strip.with_min_x(strip.right() - 140.);
        let bb = STACKS[stack];
        label(
            ui,
            strip.left_center(),
            format_args!("{bb} bb chart checks down"),
            14.,
            MUTED,
        );
        let hint = format!("Return to the {bb} bb chart. All boards check down after preflop.");
        if lesson_button(ui, back, RETURN, &hint)
            || (!visit.practicing() && practice::shortcut(ui, Key::Escape))
        {
            self.visit = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(LESSON)));
            ui.ctx().request_discard("Return to chart");
        } else {
            table.show(ui, body, gap, Some(visit));
        }
        true
    }

    pub fn leave(&mut self) {
        self.drill = None;
        self.flop.close();
        self.library.cancel();
        self.stack = None;
        self.line.clear();
    }

    pub fn show(&mut self, ui: &mut Ui, area: Rect, gap: f32, busy: bool) -> Option<Setup> {
        let can_focus = ui.is_enabled() && ui.memory(|m| m.allows_interaction(ui.layer_id()));
        let mut focus = self.focus && can_focus;
        let Some(stack) = self.stack else {
            if can_focus {
                self.focus = false;
            }
            if let Some(next) = welcome(ui, area, focus) {
                self.select(ui, next);
            }
            return None;
        };
        let cap = STACKS[stack] * 2;
        if let Some(next) = stacks(ui, area.min + vec2(0., 19.), self.stack, false) {
            self.select(ui, next);
            return None;
        }
        let Some(book) = self.library.open(ui.ctx(), stack) else {
            let card = Rect::from_center_size(area.center(), vec2(580., 96.));
            panel(ui, card);
            let status = self
                .library
                .error
                .as_deref()
                .unwrap_or("Calculating all starting hands on this Mac…");
            label(ui, card.left_center() + vec2(24., 0.), status, 17., TEXT);
            readout(
                ui,
                card.with_max_x(card.right() - 140.),
                "chart status",
                || status.into(),
            );
            let command = if self.library.error.is_some() {
                "Close"
            } else {
                "Cancel"
            };
            if button(
                ui,
                rect(card.right() - 128., card.center().y - 18., 104., 36.),
                command,
                None,
            ) {
                self.leave();
                self.focus = true;
                ui.ctx().request_discard("Close chart calculation");
            }
            return None;
        };
        let index = self.line.last().map_or(0, |&(_, i)| i);
        let node = book.tree.node(index).unwrap();
        if let Page::Decision(chart) = &book.pages[index] {
            if let Some(drill) = &mut self.drill {
                if self.focus || !drill.show(ui, area, book, chart, cap, &self.line) {
                    self.drill = None;
                    self.focus = true;
                    ui.ctx().request_discard("Return to the heads-up chart");
                }
                return None;
            }
            if let Some(drill) = practice::start(ui, area, chart) {
                self.drill = Some(drill);
                self.focus = false;
                ui.ctx().request_discard("Practice this preflop decision");
                return None;
            }
        }
        let quality = format!(
            "Stock  ·  {} fixed rounds  ·  Gap {:.5} bb",
            book.iterations, book.gap_bb
        );
        let info = "Gap is the average gain from a best response.";
        right(ui, area.right_top() + vec2(0., 18.), &quality, 16., TEXT);
        right(ui, area.right_top() + vec2(0., 46.), info, 14., MUTED);
        label(
            ui,
            area.min + vec2(0., 46.),
            "All starting hands  ·  No rake  ·  Every board checked down",
            14.,
            MUTED,
        );
        readout(ui, area.with_max_y(area.top() + 58.), "chart rules", || {
            format!("{RULES}. {quality}. {info}")
        });

        let body = area.with_min_y(area.top() + 64.);
        let path = history(book, &self.line, cap);
        if self.flop.active {
            let draft = self.flop.show(ui, body, book, &self.line, &path, busy);
            if !self.flop.active {
                self.focus = true;
            }
            return draft;
        }
        let r = rect(area.left() + 505., area.top() + 1., 136., 36.);
        let hint = "Try flop betting in a separate 4 bb Table lesson. Your chart stays here.";
        ui.painter().text(
            r.center_bottom() + vec2(0., 9.),
            Align2::CENTER_CENTER,
            "4 bb · Flop betting",
            FontId::proportional(14.),
            BLUE,
        );
        if lesson_button(ui, r, LESSON, hint) {
            self.visit = Some(table::ChartVisit::default());
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(RETURN)));
            ui.ctx().request_discard("Try flop betting");
            return None;
        }
        let split = body.left() + body.width() * 0.49;
        let left = body.with_max_x(split);
        let right = body.with_min_x(split + gap);
        panel(ui, left);
        panel(ui, right);
        let grid = left.shrink(13.);
        let r = right.shrink(18.);
        let nav = r.right_top();
        let mut offer = false;
        let next = match &book.pages[index] {
            Page::Decision(chart) => {
                grid::show(ui, grid, chart, cap, &mut self.hand, focus);
                focus = false;
                decision::show(ui, r, node, chart, cap, self.hand, &path)
            }
            Page::End(reach) => {
                let (&(action, _), prior) = self.line.split_last().expect("terminal action");
                let parent = prior.last().map_or(0, |&(_, i)| i);
                let Page::Decision(chart) = &book.pages[parent] else {
                    unreachable!("every action starts at a decision")
                };
                grid::previous(ui, grid, chart, cap, self.hand, action);
                finish::settlement(ui, r, node, cap, reach.probability, &path);
                finish::last_move(
                    ui,
                    r,
                    book.tree.node(parent).unwrap(),
                    chart,
                    cap,
                    self.hand,
                    action,
                );
                offer = reach.probability > 0.
                    && node.live_mask().count_ones() == 2
                    && node.bets().iter().all(|&bet| bet < cap);
                None
            }
        };
        if can_focus {
            self.focus = false;
        }
        if let Some(step) = next {
            self.line.push(step);
        } else if !self.line.is_empty() {
            let back = button_response(ui, rect(nav.x - 144., nav.y, 68., 34.), "Back", None);
            back.widget_info(|| {
                WidgetInfo::labeled(Role::Button, back.enabled(), "Back one decision")
            });
            if focus {
                back.request_focus();
            }
            if back.clicked() {
                self.line.pop();
            } else if button(ui, rect(nav.x - 68., nav.y, 68., 34.), "Start", None) {
                self.line.clear();
            } else {
                if offer && finish::study_button(ui, r) {
                    self.flop.open();
                    ui.ctx().request_discard("Preview a chart flop");
                }
                return None;
            }
        } else {
            return None;
        }
        self.focus = true;
        ui.ctx().request_discard("Follow preflop line");
        None
    }

    fn select(&mut self, ui: &Ui, next: usize) {
        self.leave();
        self.stack = Some(next);
        self.focus = true;
        ui.ctx().request_discard("Change chart stack");
    }
}

fn lesson_button(ui: &Ui, r: Rect, name: &str, hint: &str) -> bool {
    let b = button_response(ui, r, name, None);
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), name));
    ui.ctx()
        .accesskit_node_builder(b.id, |n| n.set_description(hint));
    b.on_hover_text(hint).clicked() && !practice::repeating(ui)
}

fn welcome(ui: &Ui, area: Rect, focus: bool) -> Option<usize> {
    let card = Rect::from_center_size(area.center(), vec2(736., 268.));
    panel(ui, card);
    let pos = |y| card.min + vec2(36., y);
    let title = "Heads-up Hold’em";
    let prompt = "Try 12 big blinds (bb). Pick a hand to compare moves, then follow a raise.";
    heading(ui, pos(44.), title, 26., TEXT);
    label(ui, pos(83.), RULES, 16., MUTED);
    label(ui, pos(123.), prompt, 17., TEXT);
    readout(ui, card.with_max_y(pos(144.).y), "chart welcome", || {
        format!("{title}. {RULES}. {prompt}")
    });
    let local = "Choose a starting stack to calculate a chart on this Mac.";
    label(ui, pos(227.), local, 15., MUTED);
    readout(ui, card.with_min_y(pos(209.).y), "chart local", || {
        local.into()
    });
    stacks(ui, pos(178.), None, focus)
}

fn stacks(ui: &Ui, center: Pos2, selected: Option<usize>, focus: bool) -> Option<usize> {
    let width = if selected.is_none() { 216. } else { 85. };
    for (i, bb) in STACKS.into_iter().enumerate() {
        let name = format!("{bb} bb");
        let r = rect(
            center.x + i as f32 * (width + 8.),
            center.y - 18.,
            width,
            36.,
        );
        let active = selected == Some(i);
        let b = button_response(ui, r, &name, active.then_some(MINT));
        b.widget_info(|| {
            WidgetInfo::selected(
                Role::Button,
                b.enabled(),
                active,
                format!("{} big blinds per player", bb),
            )
        });
        ui.ctx()
            .accesskit_node_builder(b.id, |n| n.set_selected(active));
        if focus && i == 1 {
            b.request_focus();
        }
        if b.clicked() && !active {
            return Some(i);
        }
    }
    None
}

fn bb(ticks: u32) -> f64 {
    f64::from(ticks) / 2.
}

fn percent(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        return "<0.01%".into();
    }
    if p < 1. && p > 0.9999 {
        return ">99.99%".into();
    }
    format!("{:.2}%", 100. * p)
}

fn action_name(action: Action, cap: u32, root: bool) -> String {
    match action {
        Action::Fold => "Fold".into(),
        Action::Call if root => "Limp".into(),
        Action::Call => "Call".into(),
        Action::Check => "Check".into(),
        Action::RaiseTo(to) if to == cap => format!("All-in {}", bb(to)),
        Action::RaiseTo(to) => format!("Raise to {}", bb(to)),
    }
}

fn history(book: &Book, line: &[(Action, usize)], cap: u32) -> String {
    if line.is_empty() {
        return "Blinds posted  ·  Button (BTN) 0.5 bb  /  Big blind (BB) 1 bb".into();
    }
    let mut node = book.tree.root();
    let mut labels = Vec::new();
    for &(action, child) in line {
        let who = ["BTN", "BB"][node.actor().unwrap()];
        let name = match action {
            Action::RaiseTo(to) if to != cap => format!("to {}", bb(to)),
            _ => action_name(action, cap, node.index() == 0),
        };
        labels.push(format!("{who} {name}"));
        node = book.tree.node(child).unwrap();
    }
    labels.join(if node.actor().is_none() {
        " / "
    } else {
        "   /   "
    })
}
