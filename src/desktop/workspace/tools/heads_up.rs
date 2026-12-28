mod decision;
mod flop;
mod grid;
mod solve;

use crate::desktop::{model::Setup, paint::*};
use eframe::egui::*;
use solve::{Book, Library, Page, STACKS};
use wsolver::table::{Action, Node};

#[derive(Default)]
pub(super) struct Charts {
    library: Library,
    flop: flop::Panel,
    stack: Option<usize>,
    line: Vec<(Action, usize)>,
    hand: usize,
    pub focus: bool,
}

const RULES: &str =
    "Equal stacks  ·  All starting hands  ·  No rake  ·  All boards run out without later bets";
const SEAT: [&str; 2] = ["Button", "Big blind"];

impl Charts {
    pub fn leave(&mut self) {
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
        let quality = format!(
            "Stock  ·  {} fixed rounds  ·  Gap {:.5} bb",
            book.iterations, book.gap_bb
        );
        let info = "Gap is the average best gain per hand against each fixed strategy.";
        right(ui, area.right_top() + vec2(0., 18.), &quality, 16., TEXT);
        right(ui, area.right_top() + vec2(0., 43.), info, 14., MUTED);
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
        let index = self.line.last().map_or(0, |&(_, i)| i);
        let node = book.tree.node(index).unwrap();
        let path = history(book, &self.line, cap);
        if self.flop.active {
            let draft = self.flop.show(ui, body, book, &self.line, &path, busy);
            if !self.flop.active {
                self.focus = true;
            }
            return draft;
        }
        let mut offer = None;
        let mut next = None;
        let nav = match &book.pages[index] {
            Page::Decision(chart) => {
                let split = body.left() + body.width() * 0.49;
                let left = body.with_max_x(split);
                let right = body.with_min_x(split + gap);
                panel(ui, left);
                panel(ui, right);
                grid::show(ui, left.shrink(13.), chart, cap, &mut self.hand, focus);
                focus = false;
                let r = right.shrink(18.);
                next = decision::show(ui, r, node, chart, cap, self.hand, &path);
                r.right_top()
            }
            Page::End(reach) => {
                let eligible = reach.probability > 0.
                    && node.live_mask().count_ones() == 2
                    && node.bets().iter().all(|&bet| bet < cap);
                let card = Rect::from_center_size(
                    body.center(),
                    vec2(752., if eligible { 312. } else { 250. }),
                );
                panel(ui, card);
                let r = card.shrink(24.);
                settlement(
                    ui,
                    r.with_max_y(r.top() + 202.),
                    node,
                    cap,
                    reach.probability,
                    &path,
                );
                if eligible {
                    offer = Some(r.left_bottom() - vec2(0., 40.));
                }
                r.right_top()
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
                let pos = offer?;
                label(
                    ui,
                    pos + vec2(194., 20.),
                    "Preview a separate Study with both ranges.",
                    15.,
                    MUTED,
                );
                if button(
                    ui,
                    Rect::from_min_size(pos, vec2(170., 40.)),
                    "Study a flop",
                    Some(MINT),
                ) {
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
    labels.join("   /   ")
}

fn settlement(ui: &Ui, r: Rect, node: Node<'_>, cap: u32, probability: f64, path: &str) {
    let bets = node.bets();
    let (title, summary, detail) = if node.live_mask().count_ones() == 1 {
        let paid = node.settle(&[0, 0]).unwrap();
        let winner = node.live_mask().trailing_zeros() as usize;
        (
            "Fold",
            format!(
                "{} wins {:+} bb net",
                SEAT[winner],
                paid.net[winner] as f64 / 2.
            ),
            "Uncalled chips return to the winner. No board is dealt.",
        )
    } else {
        let title = if bets[0] == cap {
            "All-in called"
        } else {
            "Checkdown with chips behind"
        };
        (
            title,
            format!(
                "Pot {} bb  ·  {} bb left per player",
                bb(bets.iter().sum()),
                bb(cap - bets[0])
            ),
            "Every possible board counts toward the result. Betting ends here.",
        )
    };
    heading(ui, r.min + vec2(0., 17.), title, 22., TEXT);
    label(ui, r.min + vec2(0., 65.), path, 16., MUTED);
    heading(ui, r.min + vec2(0., 112.), &summary, 22., MINT);
    label(ui, r.min + vec2(0., 151.), detail, 16., TEXT);
    let frequency = if probability == 0. {
        "Unreached line  ·  This result is hypothetical.".into()
    } else {
        format!("Line frequency  ·  {} of all deals", percent(probability))
    };
    label(ui, r.min + vec2(0., 186.), &frequency, 15., MUTED);
    readout(ui, r, "chart end", || {
        format!("{title}. {path}. {summary}. {detail} {frequency}")
    });
}
