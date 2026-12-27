//! A separate deal from the Study decision. Free practice stays paused behind it.
mod felt;

use super::*;
use std::{thread, time::Duration};
use wsolver::{
    navigation::Action,
    play::{Grade as Evaluation, Hand as Game, Outcome, Phase, View},
};

pub(super) struct Table {
    state: State,
    prior: usize,
    last: Option<(String, Evaluation)>,
}

enum State {
    Playing(Game),
    Solving(thread::JoinHandle<Game>),
    Unavailable(&'static str),
}

enum Command {
    Choose(usize),
    Advance,
    Deal,
    New,
    Leave,
}

impl Table {
    pub(super) fn new(study: &Study, index: usize) -> Self {
        let seed = RandomState::new().hash_one(());
        let state = match Game::new(study.solved.clone(), index, seed) {
            Ok(hand) => State::Playing(hand),
            Err(reason) => State::Unavailable(reason),
        };
        Self {
            state,
            prior: study.decisions[index].path.len(),
            last: None,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, study: &Study, index: usize) -> bool {
        let modal = Modal::new(Id::unique("play hand"))
            .frame(
                Frame::new()
                    .inner_margin(22)
                    .corner_radius(18)
                    .fill(PANEL)
                    .stroke(Stroke::new(1., LINE)),
            )
            .backdrop_color(BG)
            .show(ui.ctx(), |ui| {
                let size =
                    (ui.ctx().content_rect().size() - Vec2::splat(92.)).min(vec2(1080., 690.));
                let (_, r) = ui.allocate_space(size);
                self.draw(ui, r)
            });

        // Keep the modal exclusive until the single worker has returned, even on Escape.
        if matches!(self.state, State::Solving(_)) {
            self.poll(ui.ctx());
            return false;
        }
        match modal.inner {
            Some(Command::Leave) => return true,
            Some(Command::New) => *self = Self::new(study, index),
            Some(Command::Deal) => self.deal(),
            Some(Command::Advance) => {
                if let State::Playing(hand) = &mut self.state {
                    // The service records any failed continuation as Phase::Stopped.
                    let _ = hand.advance();
                }
            }
            Some(Command::Choose(i)) => {
                if let State::Playing(hand) = &mut self.state {
                    let v = hand.view();
                    let key = v.choices[i].key.clone();
                    let name = move_label(&priced(v.choices[i].action, v.price), i).0;
                    match hand.choose(&key) {
                        Ok(grade) => self.last = Some((name, grade)),
                        Err(reason) => self.state = State::Unavailable(reason),
                    }
                }
            }
            None => return false,
        }
        ui.ctx().request_repaint();
        false
    }

    fn deal(&mut self) {
        let failed = State::Unavailable("Could not start the next street.");
        let State::Playing(mut hand) = std::mem::replace(&mut self.state, failed) else {
            return;
        };
        if let Ok(job) = thread::Builder::new().spawn(move || {
            let _ = hand.advance();
            hand
        }) {
            self.state = State::Solving(job);
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if let State::Solving(job) = &self.state
            && !job.is_finished()
        {
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        let failed = State::Unavailable("The next street could not finish.");
        if let State::Solving(job) = std::mem::replace(&mut self.state, failed)
            && let Ok(hand) = job.join()
        {
            self.state = State::Playing(hand);
        }
        ctx.request_repaint();
    }

    fn draw(&self, ui: &mut Ui, r: Rect) -> Option<Command> {
        let top = r.min + vec2(0., 18.);
        heading(ui, top, "Play hand", 24., TEXT);
        label(
            ui,
            top + vec2(140., 0.),
            "Fresh deal from Study   ·   Separate from session totals and History",
            14.,
            MUTED,
        );
        let back = rect(r.right() - 154., r.top(), 154., 36.);
        if let State::Solving(_) = self.state {
            let at = r.center();
            ui.put(
                Rect::from_center_size(at - vec2(0., 56.), Vec2::splat(36.)),
                Spinner::new().color(MINT),
            );
            centered(ui, at, "Solving the next street…", 22., TEXT);
            centered(
                ui,
                at + vec2(0., 36.),
                "Using the ranges that reached this line and the original solve limits.",
                15.,
                MUTED,
            );
            return None;
        }
        let key = shortcut(ui);
        if key == Some(Key::Escape)
            || (button(ui, back, "Back to Practice", None) && !repeating(ui))
        {
            return Some(Command::Leave);
        }
        let State::Playing(hand) = &self.state else {
            if let State::Unavailable(reason) = self.state {
                centered(
                    ui,
                    r.center() - vec2(0., 20.),
                    "Play unavailable",
                    23.,
                    GOLD,
                );
                centered(ui, r.center() + vec2(0., 16.), reason, 16., TEXT);
            }
            return None;
        };
        let v = hand.view();
        let skip = rect(back.left() - 124., back.top(), 114., 36.);
        if matches!(v.phase, Phase::Hero | Phase::Opponent | Phase::NextStreet)
            && button(ui, skip, "New hand", None)
            && !repeating(ui)
        {
            return Some(Command::New);
        }
        let controls = r.with_min_y(r.bottom() - 127.);
        let body = r.with_min_y(r.top() + 58.).with_max_y(controls.top() - 19.);
        let line = body.with_min_x(body.right() - 282.);
        felt::show(ui, body.with_max_x(line.left() - 18.), &v);
        felt::line(ui, line, &v, self.prior);
        ui.painter()
            .hline(r.x_range(), controls.top() - 4., Stroke::new(1., LINE));
        if v.phase == Phase::Hero {
            let at = controls.min + vec2(0., 23.);
            heading(ui, at, "Your turn", 21., TEXT);
            right(
                ui,
                pos2(r.right(), at.y),
                format!("Press 1–{} or click   ·   Amounts in bb", v.choices.len()),
                14.,
                MUTED,
            );
            let actions = v.choices.iter().map(|c| priced(c.action, v.price));
            return action_buttons(ui, controls.with_min_y(controls.top() + 48.), actions, key)
                .map(Command::Choose);
        }
        self.feedback(ui, controls, &v)
    }

    fn feedback(&self, ui: &Ui, r: Rect, v: &View<'_>) -> Option<Command> {
        let (title, color, next) = match v.phase {
            Phase::Opponent => (
                "Opponent to act",
                TEXT,
                Some(("Show reply", Command::Advance)),
            ),
            Phase::NextStreet => {
                let deal = if v.board.len() == 3 {
                    "Deal turn"
                } else {
                    "Deal river"
                };
                ("Street complete", TEXT, Some((deal, Command::Deal)))
            }
            Phase::Fold { folder } if folder == v.hero => {
                ("You folded  ·  Opponent wins", TEXT, None)
            }
            Phase::Fold { .. } => ("Opponent folded  ·  You win", MINT, None),
            Phase::Showdown { outcome, .. } => match outcome {
                Outcome::Win => ("You win at showdown", MINT, None),
                Outcome::Loss => ("Opponent wins at showdown", TEXT, None),
                Outcome::Split => ("Split pot at showdown", GOLD, None),
            },
            Phase::Stopped(_) => ("Hand stopped", GOLD, None),
            Phase::Hero => return None,
        };
        let at = r.min + vec2(0., 23.);
        heading(ui, at, title, 21., color);
        if let Some((name, grade)) = &self.last {
            let text = format!(
                "Your last choice   {name}    ·    EV {} bb    ·    Best EV {} bb    ·    EV loss {} bb",
                bb(grade.chosen_ev.into()),
                bb(grade.best_ev.into()),
                bb(grade.loss.into())
            );
            ui.painter().text(
                at + vec2(0., 39.),
                Align2::LEFT_CENTER,
                &text,
                fit(ui, &text, 16., r.width() - 210.),
                TEXT,
            );
        }
        let note = match v.phase {
            Phase::Stopped(reason) => reason,
            Phase::NextStreet => {
                "The next card starts a fresh solve with the ranges that reached this line."
            }
            Phase::Opponent => "The opponent uses the same hidden hand and the solved strategy.",
            _ => {
                "EV loss compares long-run values from the street start. The result above is for this deal."
            }
        };
        label(ui, at + vec2(0., 79.), note, 15., MUTED);
        let (name, command) = next.unwrap_or(("New hand", Command::New));
        let area = rect(r.right() - 181., r.top() + 35., 181., 56.);
        (button(ui, area, name, Some(MINT)) && !repeating(ui)).then_some(command)
    }
}

fn centered(ui: &Ui, at: Pos2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(at, Align2::CENTER_CENTER, text, bold(size), color);
}

// Native calls carry the street total. Only the displayed cost is incremental.
fn priced(mut action: Action, price: f32) -> Action {
    if action.kind == Kind::Call {
        action.amount = price;
    }
    action
}
