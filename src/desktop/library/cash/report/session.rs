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

#[derive(Clone, Copy)]
pub(super) struct Played {
    pub(super) cards: [u8; 2],
    choice: usize,
    ev: [f32; 2],
    frequency: [f32; 2],
}

impl Played {
    pub(super) fn show(self, ui: &Ui, r: Rect, line: &deal::Line) {
        let at = |x, y| r.min + vec2(x, y);
        super::super::practice::cards(ui, at(23., 20.), &self.cards, 57.);
        heading(ui, at(166., 55.), "Your exact hand", 20., MINT);
        let chose = format!("You chose {}", line.actions[self.choice].name);
        label(ui, at(166., 84.), &chose, 16., TEXT);
        label(ui, at(23., 140.), "Action", 15., MUTED);
        right(ui, at(270., 140.), "Hand mix", 15., MUTED);
        right(ui, at(420., 140.), "EV (bb)", 15., MUTED);
        let mut text = format!("Study your {}. {chose}.", card_names(&self.cards));
        for (i, a) in line.actions.iter().enumerate() {
            let y = 184. + 45. * i as f32;
            let freq = deal::frequency(self.frequency[i].into());
            let ev = deal::bb(self.ev[i].into());
            heading(ui, at(23., y), &a.name, 17., a.color);
            right(ui, at(270., y), &freq, 17., TEXT);
            right(ui, at(420., y), &ev, 17., TEXT);
            text += &format!(" {}. Hand mix {freq}. EV {ev} big blinds.", a.name)
        }
        let hint = "The range averages hands that reach this decision. Hand mix uses your exact cards. EV counts from the start of the flop.";
        paragraph(ui, r.shrink(23.).with_min_y(r.top() + 267.), hint, MUTED);
        readout(ui, r, "held cards", || format!("{text} {hint}"));
    }
}

pub(super) struct Session {
    inspect: Option<([u8; 3], Played)>,
    retry: Option<Retry>,
    draws: [[f64; 2]; N],
    // A fixed shuffle is cycled for the five deals. Hands still use fresh draws.
    rotation: Vec<[u8; 3]>,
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
        let rotate = self.training && self.rotate && support.boards > 1;
        let mode = if rotate { "in rotation" } else { "by reach" };
        let tip = format!(
            "Play {N} deals {mode} from {} saved flop{plural} and {} board–hand pairs. Repeats are possible. No history is saved.",
            support.boards, support.hands
        );
        let name = if self.training { "Start 5 deals" } else { PLAY };
        let start = button_response(ui, r, name, Some(MINT));
        start.widget_info(|| {
            WidgetInfo::labeled(Role::Button, start.enabled(), format!("{name}. {tip}"))
        });
        if start.on_hover_text(tip).clicked() && !repeating(ui) {
            let order = if rotate {
                self.playable_flops().collect()
            } else {
                Vec::new()
            };
            self.session = Some(Session::new(ui, order));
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
        if let Some((board, cards)) = session.inspect.take() {
            let mut target = self.board(board);
            target.hand = Some(cards);
            self.detail = Some(target);
            self.focus = true;
            ui.ctx()
                .request_discard("Preview hand before replacing Study");
        }
        self.session = Some(session);
    }
}

impl Session {
    fn new(ui: &Ui, mut rotation: Vec<[u8; 3]>) -> Self {
        let shuffle = RandomState::new();
        rotation.sort_by_cached_key(|board| shuffle.hash_one(board));
        let unit = || (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64;
        Self {
            inspect: None,
            retry: None,
            rotation,
            draws: std::array::from_fn(|_| [unit(), unit()]),
            choices: [None; N],
            turn: 0,
            cost: 0.,
            changed: ui.ctx().cumulative_frame_nr(),
        }
    }
    fn hand<'a>(&self, source: &drill::Line<'a>, index: usize) -> drill::Deal<'a> {
        let [b, h] = self.draws[index];
        let mut selected = source.clone();
        if !self.rotation.is_empty() {
            let board = self.rotation[index % self.rotation.len()];
            selected = selected
                .retain_boards(|f| f.cards == board)
                .expect("fixed eligible board");
        }
        selected.deal(b, h).expect("verified pool and unit draws")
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
        let mode = if self.rotation.is_empty() {
            "By reach"
        } else {
            "Rotation"
        };
        let title = format!(
            "{game}  ·  {n} {noun}  ·  {} board–hand pairs  ·  {mode}",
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
        let hand = self.hand(source, index);
        let moves = deal::play::felt(ui, body, line, &hand.question, &progress);
        let answer = |i: usize| {
            hand.answer(&hand.question.actions[i].0)
                .expect("same hand and action")
        };
        if let Some(i) = choice {
            let last = self.retry.is_some() || self.turn + 1 == N;
            let rotation = (!self.rotation.is_empty()).then(|| {
                let cycle = self.rotation.len();
                let repeats = (0..N).filter(|n| n % cycle == index % cycle).count();
                (repeats, N)
            });
            let next = deal::play::feedback(
                ui,
                moves,
                line,
                &answer(i),
                deal::play::Feedback {
                    method: "Stock",
                    last,
                    first,
                    rotation,
                },
            );
            let study = button_response(
                ui,
                Rect::from_min_size(moves.min + vec2(0., 66.), vec2(126., 45.)),
                "Study hand",
                Some(BLUE),
            );
            study.widget_info(|| WidgetInfo::labeled(Role::Button, study.enabled(), "Study hand"));
            if ready && (study.clicked() || key(Key::S)) {
                let a = answer(i);
                self.inspect = Some((
                    hand.question.board,
                    Played {
                        cards: hand.question.cards,
                        choice: i,
                        ev: std::array::from_fn(|c| a.moves[c].ev),
                        frequency: std::array::from_fn(|c| a.moves[c].frequency),
                    },
                ));
                return;
            }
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
