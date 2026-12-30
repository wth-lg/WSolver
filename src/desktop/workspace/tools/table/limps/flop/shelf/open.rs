use super::{
    super::{Screen, play::spot::Drill},
    Book, Entry,
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::{Arc, atomic::AtomicBool};
use wsolver::table::sampled::six::flop::{Exercise, Study};

#[derive(Default)]
pub(super) struct Panel {
    view: Screen<Game>,
    last_new: u32,
    paused: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Start {
    Resume,
    Repeat,
    Fresh,
}

struct Game {
    drill: Drill,
    board: [u8; 3],
    study: Arc<Study>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.view.stop();
    }
}

impl Panel {
    pub fn start(&mut self, entry: Entry, mode: Start) {
        self.paused = false;
        self.view = Screen::First;
        let mut first = 0;
        if mode == Start::Fresh {
            let questions = &entry.exercise.questions;
            let through = questions
                .last()
                .unwrap()
                .round
                .saturating_add((Exercise::SIZE - questions.len()) as u32);
            let previous = self.last_new.max(through);
            let Some(end) = previous.checked_add(Exercise::SIZE as u32) else {
                self.view = Screen::Error("No draws left for a new set.".into());
                return;
            };
            first = previous + 1;
            self.last_new = end;
        }
        self.view = Screen::launch(move |stop| resume(entry, mode, first, stop));
    }

    pub fn closed(&self) -> bool {
        self.paused || matches!(self.view, Screen::First)
    }

    pub fn paused(&mut self, book: &Book) -> Option<&str> {
        if !self.paused {
            return None;
        }
        let current = match &self.view {
            Screen::Ready(game) => game.drill.origin(),
            _ => None,
        };
        if !current.is_some_and(|entry| book.entries().contains(entry)) {
            self.view = Screen::First;
            self.paused = false;
            return None;
        }
        match &self.view {
            Screen::Ready(game) => game.drill.origin().map(|e| e.name.as_str()),
            _ => None,
        }
    }
    pub fn reopen(&mut self) {
        self.paused = false;
    }

    pub fn show(&mut self, ui: &mut Ui, row: Rect, body: Rect) -> bool {
        if self.paused {
            return false;
        }
        if self.view.running(
            ui,
            row,
            body,
            "Reopening your drill…",
            "Rebuilding the line and checking your first choices",
        ) {
            return true;
        }
        let close = match &mut self.view {
            Screen::Ready(game) => {
                let left = body.with_max_x(body.left() + body.width() * 0.524);
                let side = body.with_min_x(left.right() + 12.);
                game.drill
                    .show(ui, row, left, side, game.board, &game.study)
            }
            Screen::Error(e) => {
                panel(ui, body);
                let text = if e.starts_with("Stopped.") {
                    "Stopped. Your saved drill is unchanged."
                } else {
                    e.as_str()
                };
                paragraph(ui, body.shrink(25.), text, CORAL);
                readout(ui, body, "unable to resume", || text.to_owned());
                button(ui, row.with_min_x(row.right() - 166.), "Saved drills", None)
            }
            _ => return false,
        };
        if close {
            self.paused = matches!(self.view, Screen::Ready(_));
            if !self.paused {
                self.view = Screen::First;
            }
            ui.ctx().request_discard("Return to saved drills");
        }
        true
    }
}

fn resume(entry: Entry, mode: Start, first: u32, stop: &AtomicBool) -> Result<Game, String> {
    if !Book::load()?.entries().contains(&entry) {
        return Err("This drill changed. Return to Saved drills and choose it again.".into());
    }
    let ex = &entry.exercise;
    let restored = ex.recover(8, stop)?.ok_or("Stopped.")?;
    let board = ex.bookmark.board()[..3].try_into().unwrap();
    let mut round = ex.questions.last().unwrap().round;
    let study = restored.study;
    let n = restored.answers.len();
    let hand = if mode != Start::Resume {
        round = if mode == Start::Repeat {
            ex.questions[0].round
        } else {
            first
        };
        study
            .practice_at(ex.bookmark.decisions(), round, None, stop)?
            .ok_or("Stopped.")?
    } else if n == ex.questions.len() && n < Exercise::SIZE {
        round = round.checked_add(1).ok_or("No draws left in this set.")?;
        study
            .practice_at(ex.bookmark.decisions(), round, None, stop)?
            .ok_or("Stopped.")?
    } else {
        restored.current
    };
    let answers = if mode == Start::Fresh {
        &[]
    } else {
        restored.answers.as_slice()
    };
    let drill = Drill::resumed(entry, round, hand, answers, mode == Start::Repeat);
    Ok(Game {
        drill,
        board,
        study,
    })
}
