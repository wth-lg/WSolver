//! A separate deal from the Study decision. Free practice stays paused behind it.
mod board;
mod felt;
mod series;

use super::*;
use std::{sync::Arc, thread, time::Duration};
use wsolver::{
    navigation::{Action, Solved},
    play::{Grade as Evaluation, Hand as Game, Outcome, Phase, View, fresh},
};

pub(super) struct Table {
    state: State,
    prior: usize,
    board_seed: Option<u64>,
    confirming: Option<board::Preview>,
    last: Option<(String, Evaluation)>,
}

enum State {
    // Cache the exact opening decision only while the hand shares that solve.
    Playing(Game, Option<(Arc<Solved>, usize)>),
    Solving(thread::JoinHandle<State>, &'static str),
    Unavailable(&'static str),
    Series(Box<series::Run>),
}

fn seed() -> u64 {
    RandomState::new().hash_one(())
}

impl State {
    fn start(solved: Arc<Solved>, index: usize) -> Self {
        match Game::new(solved.clone(), index, seed()) {
            Ok(hand) => Self::Playing(hand, Some((solved, index))),
            Err(reason) => Self::Unavailable(reason),
        }
    }

    fn worker(&mut self, title: &'static str, run: impl FnOnce() -> Self + Send + 'static) {
        // Release the previous game before the worker allocates a new solve.
        *self = Self::Unavailable("Could not start a local solve.");
        if let Ok(job) = thread::Builder::new().spawn(run) {
            *self = Self::Solving(job, title);
        }
    }
}

enum Command {
    Choose(usize),
    Advance,
    Deal,
    New,
    Preview(board::Preview),
    Start,
    Cancel,
    Redraw,
    Original,
    Leave,
}

impl Table {
    pub(super) fn new(study: &Study, index: usize) -> Self {
        Self {
            state: State::start(study.solved.clone(), index),
            board_seed: None,
            confirming: None,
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
                if let State::Series(run) = &mut self.state {
                    return run.show(ui, r, study, index).then_some(Command::Leave);
                }
                self.draw(ui, r, study)
            });

        // Keep the modal exclusive until the single worker has returned, even on Escape.
        if matches!(self.state, State::Solving(..)) {
            self.poll(ui.ctx());
            return false;
        }
        match modal.inner {
            Some(Command::Leave) => return true,
            Some(Command::Original) => *self = Self::new(study, index),
            Some(Command::Preview(mode)) => self.confirming = Some(mode),
            Some(Command::Start) => {
                self.confirming = None;
                self.state = State::Series(Box::new(series::Run::start(study, index)));
            }
            Some(Command::Cancel) => self.confirming = None,
            Some(Command::Redraw) => {
                self.confirming = None;
                self.board_seed = Some(seed());
                self.restart(study, index, false);
            }
            Some(Command::New) => {
                self.restart(study, index, true);
            }
            Some(Command::Deal) => self.deal(),
            Some(Command::Advance) => {
                if let State::Playing(hand, _) = &mut self.state {
                    // The service records any failed continuation as Phase::Stopped.
                    let _ = hand.advance();
                }
            }
            Some(Command::Choose(i)) => {
                if let State::Playing(hand, _) = &mut self.state {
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

    fn restart(&mut self, study: &Study, index: usize, same_board: bool) {
        self.last = None;
        if same_board && let State::Playing(_, Some((solved, start))) = &self.state {
            self.state = State::start(solved.clone(), *start);
            return;
        }
        let Some(board_seed) = self.board_seed else {
            *self = Self::new(study, index);
            return;
        };
        let source = study.solved.clone();
        self.state.worker("Solving your board…", move || {
            match fresh::solve(&source, index, board_seed) {
                Ok((solved, start)) => State::start(Arc::new(solved), start),
                Err(reason) => State::Unavailable(reason),
            }
        });
    }

    fn deal(&mut self) {
        let failed = State::Unavailable("Could not start the next street.");
        let State::Playing(mut hand, _) = std::mem::replace(&mut self.state, failed) else {
            return;
        };
        // Release the opening solution on advance. New hand can rebuild that
        // same board from its seed, independently of the later runout.
        self.state.worker("Solving the next street…", move || {
            let _ = hand.advance();
            State::Playing(hand, None)
        });
    }

    fn poll(&mut self, ctx: &Context) {
        if let State::Solving(job, _) = &self.state
            && !job.is_finished()
        {
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        let failed = State::Unavailable("The local solve could not finish.");
        if let State::Solving(job, _) = std::mem::replace(&mut self.state, failed)
            && let Ok(next) = job.join()
        {
            self.state = next;
        }
        ctx.request_repaint();
    }

    fn draw(&self, ui: &mut Ui, r: Rect, study: &Study) -> Option<Command> {
        let top = r.min + vec2(0., 18.);
        heading(ui, top, "Play hand", 24., TEXT);
        let fresh = self.board_seed.is_some();
        let title = if fresh { "Fresh board" } else { "Study board" };
        heading(
            ui,
            top + vec2(140., -10.),
            title,
            15.,
            if fresh { MINT } else { TEXT },
        );
        label(
            ui,
            top + vec2(140., 11.),
            "Outside session totals and History",
            14.,
            MUTED,
        );
        let back = rect(r.right() - 154., r.top(), 154., 36.);
        if let State::Solving(_, title) = self.state {
            let at = r.center();
            ui.put(
                Rect::from_center_size(at - vec2(0., 56.), Vec2::splat(36.)),
                Spinner::new().color(MINT),
            );
            centered(ui, at, title, 22., TEXT);
            centered(
                ui,
                at + vec2(0., 36.),
                "Using the original solve limits. Play resumes when the solve finishes.",
                15.,
                MUTED,
            );
            return None;
        }
        let key = shortcut(ui);
        if let Some(mode) = self.confirming {
            return board::preview(ui, r, study, mode, key);
        }
        if key == Some(Key::Escape)
            || (button(ui, back, "Back to Practice", None) && !repeating(ui))
        {
            return Some(Command::Leave);
        }
        let skip = rect(back.left() - 124., back.top(), 114., 36.);
        let active = match &self.state {
            State::Playing(hand, _) => matches!(
                hand.view().phase,
                Phase::Hero | Phase::Opponent | Phase::NextStreet
            ),
            _ => false,
        };
        let change = if active {
            skip.translate(vec2(-124., 0.))
        } else {
            skip
        };
        if (fresh || matches!(self.state, State::Playing(..)))
            && button(ui, change, "New board", None)
            && !repeating(ui)
        {
            return Some(Command::Preview(board::Preview::One));
        }
        if !fresh
            && matches!(self.state, State::Playing(..))
            && button(
                ui,
                change.translate(vec2(-124., 0.)),
                "Five boards",
                Some(MINT),
            )
            && !repeating(ui)
        {
            return Some(Command::Preview(board::Preview::Five));
        }
        if fresh
            && button(
                ui,
                rect(change.left() - 146., back.top(), 136., 36.),
                "Use Study board",
                None,
            )
            && !repeating(ui)
        {
            return Some(Command::Original);
        }
        let State::Playing(hand, _) = &self.state else {
            if let State::Unavailable(reason) = self.state {
                centered(
                    ui,
                    r.center() - vec2(0., 20.),
                    "Play unavailable",
                    23.,
                    GOLD,
                );
                centered(ui, r.center() + vec2(0., 16.), reason, 16., TEXT);
                let tip = if fresh {
                    "“Use Study board” brings you back to the original decision."
                } else {
                    "Return to Study to check your line and solve settings."
                };
                centered(ui, r.center() + vec2(0., 52.), tip, 15., MUTED);
            }
            return None;
        };
        let v = hand.view();
        if active && button(ui, skip, "New hand", None) && !repeating(ui) {
            return Some(Command::New);
        }
        let controls = table(ui, r, &v, self.prior);
        if v.phase == Phase::Hero {
            return question(ui, controls, &v, key).map(Command::Choose);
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

fn table(ui: &mut Ui, r: Rect, v: &View<'_>, prior: usize) -> Rect {
    let controls = r.with_min_y(r.bottom() - 127.);
    let body = r.with_min_y(r.top() + 58.).with_max_y(controls.top() - 19.);
    let line = body.with_min_x(body.right() - 282.);
    felt::show(ui, body.with_max_x(line.left() - 18.), v);
    felt::line(ui, line, v, prior);
    ui.painter()
        .hline(r.x_range(), controls.top() - 4., Stroke::new(1., LINE));
    controls
}

fn question(ui: &Ui, controls: Rect, v: &View<'_>, key: Option<Key>) -> Option<usize> {
    let at = controls.min + vec2(0., 23.);
    heading(ui, at, "Your turn", 21., TEXT);
    right(
        ui,
        pos2(controls.right(), at.y),
        format!("Press 1–{} or click   ·   Amounts in bb", v.choices.len()),
        14.,
        MUTED,
    );
    let actions = v.choices.iter().map(|c| priced(c.action, v.price));
    action_buttons(ui, controls.with_min_y(controls.top() + 48.), actions, key)
}
