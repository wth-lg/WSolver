//! A deal stays fixed between frames, including the transition to feedback.
mod results;
use super::super::practice::repeating;
use super::{Comparison, deal, drill};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};

const N: usize = 5;
const PLAY: &str = "Practice line";

struct Retry {
    index: usize,
    choice: Option<usize>,
}

pub(super) struct Session {
    retry: Option<Retry>,
    draws: [[f64; 2]; N],
    choices: [Option<usize>; N],
    turn: usize,
    cost: f64,
    changed: u64,
}

pub(super) fn pool(state: &Comparison) -> Result<drill::Line<'_>, drill::Unavailable> {
    let path = &state.data.decisions()[state.paths[state.active]];
    let keys = path.line.iter().map(String::as_str).collect::<Vec<_>>();
    state
        .practice
        .line(&keys)?
        .retain_boards(|f| state.filters.current.matches(f))
}

impl Comparison {
    pub(super) fn offer(&mut self, ui: &Ui, r: Rect) -> bool {
        let Ok(line) = pool(self) else {
            label(ui, r.left_center(), "No priced hands", 15., MUTED);
            readout(ui, r, "no practice", || {
                "This line has no complete set of action prices.".into()
            });
            return false;
        };
        let support = line.support();
        let plural = if support.boards == 1 { "" } else { "s" };
        let tip = format!(
            "Play {N} deals by reach from {} saved flop{plural} and {} board–hand pairs. Repeats are possible. No history is saved.",
            support.boards, support.hands
        );
        let name = if self.training { "Start 5 deals" } else { PLAY };
        let start = button_response(ui, r, name, Some(MINT));
        start.widget_info(|| {
            WidgetInfo::labeled(Role::Button, start.enabled(), format!("{name}. {tip}"))
        });
        if start.on_hover_text(tip).clicked() && !repeating(ui) {
            self.session = Some(Session::new(ui));
            ui.ctx().request_discard("Deal a saved hand");
            return true;
        }
        false
    }
    pub(super) fn play(&mut self, ui: &mut Ui, r: Rect) {
        let mut session = self.session.take().expect("active practice");
        let game = if self.family.is_some() {
            "100 bb  ·  Assumed ranges"
        } else {
            "20 bb  ·  Heads-up"
        };
        if let Ok(line) = pool(self) {
            session.show(
                ui,
                r,
                &line,
                &self.lines[self.paths[self.active]],
                game,
                self.training,
            );
        } else {
            heading(
                ui,
                r.left_top() + vec2(0., 30.),
                "No eligible hands. Press Esc to return.",
                18.,
                GOLD,
            );
        }
        self.session = Some(session);
    }
}

impl Session {
    fn new(ui: &Ui) -> Self {
        let unit = || (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64;
        Self {
            retry: None,
            draws: std::array::from_fn(|_| [unit(), unit()]),
            choices: [None; N],
            turn: 0,
            cost: 0.,
            changed: ui.ctx().cumulative_frame_nr(),
        }
    }
    pub(super) fn cancel_retry(&mut self, ui: &Ui) -> bool {
        if self.retry.take().is_none() {
            return false;
        }
        self.changed = ui.ctx().cumulative_frame_nr();
        ui.ctx().request_discard("Return to first attempts");
        true
    }
    fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        source: &drill::Line<'_>,
        line: &deal::Line,
        game: &str,
        training: bool,
    ) {
        let ui = &ui.new_child(
            UiBuilder::new()
                .max_rect(r)
                .id_salt(("cash practice", self.changed)),
        );
        let frame = ui.ctx().cumulative_frame_nr();
        let first = frame == self.changed;
        let ready = !first
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !Popup::is_any_open(ui.ctx())
            && ui.input(|i| i.focused)
            && !repeating(ui);
        let key = |k| ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let support = source.support();
        let n = support.boards;
        let noun = if n == 1 { "flop" } else { "flops" };
        let title = format!(
            "{game}  ·  {n} {noun}  ·  {} board–hand pairs  ·  By reach",
            support.hands
        );
        let top = r.left_top() + vec2(0., 20.);
        deal::fit(
            ui,
            rect(r.left() + 155., r.top(), 555., 40.),
            &title,
            15.,
            TEXT,
        );
        readout(ui, r.with_max_y(r.top() + 40.), "cash pool", || {
            format!("{title}. Pairs count a hand on a specific board. Deals can repeat.")
        });
        if button(
            ui,
            rect(r.right() - 166., r.top(), 166., 39.),
            if self.retry.is_some() {
                "Back to results"
            } else if training {
                "Back to setup"
            } else {
                "Back to report"
            },
            None,
        ) && ready
        {
            ui.close();
            return;
        }
        let body = r.with_min_y(r.top() + 54.);
        let (index, choice, progress) = if let Some(retry) = &self.retry {
            (
                retry.index,
                retry.choice,
                format!("Retry deal {}", retry.index + 1),
            )
        } else if self.turn == N {
            heading(ui, top, "Results", 23., MINT);
            self.results(ui, body, source, line, first, ready);
            return;
        } else {
            (
                self.turn,
                self.choices[self.turn],
                format!("Deal {} of {N}", self.turn + 1),
            )
        };
        heading(ui, top, &progress, 19., MINT);
        for i in 0..N {
            let color = if self.choices[i].is_some() {
                MINT
            } else {
                LINE
            };
            ui.painter()
                .rect_filled(rect(top.x + 20. * i as f32, top.y + 18., 16., 4.), 2, color);
        }
        let [b, h] = self.draws[index];
        let hand = source.deal(b, h).expect("verified pool and unit draws");
        let moves = deal::play::felt(ui, body, line, &hand.question, &progress);
        let answer = |i: usize| {
            hand.answer(&hand.question.actions[i].0)
                .expect("same hand and action")
        };
        if let Some(i) = choice {
            let last = self.retry.is_some() || self.turn + 1 == N;
            let next = deal::play::feedback(ui, moves, line, &answer(i), "Stock", last, first);
            if ready && (next || key(Key::N)) {
                if self.retry.take().is_none() {
                    self.turn += 1;
                }
            } else {
                return;
            }
        } else if let Some(i) = deal::play::choose(ui, moves, line, key)
            && ready
        {
            if let Some(retry) = &mut self.retry {
                retry.choice = Some(i);
            } else {
                self.choices[self.turn] = Some(i);
                self.cost += answer(i).loss;
            }
        } else {
            return;
        }
        self.changed = frame;
        ui.ctx().request_discard("Advance practice");
    }
}
