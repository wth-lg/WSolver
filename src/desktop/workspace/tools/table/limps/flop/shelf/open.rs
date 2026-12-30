use super::{
    super::{Screen, play::spot::Drill},
    Book, Entry,
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::{Arc, atomic::AtomicBool};
use wsolver::table::sampled::six::flop::{Exercise, Study};

#[derive(Default)]
pub(super) struct Panel(Screen<Game>);

struct Game {
    drill: Drill,
    board: [u8; 3],
    study: Arc<Study>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Panel {
    pub fn start(&mut self, entry: Entry) {
        self.0 = Screen::launch(move |stop| resume(entry, stop));
    }

    pub fn closed(&self) -> bool {
        matches!(self.0, Screen::First)
    }

    pub fn show(&mut self, ui: &mut Ui, row: Rect, body: Rect) -> bool {
        if self.0.running(
            ui,
            row,
            body,
            "Reopening your drill…",
            "Rebuilding the line and checking your first choices",
        ) {
            return true;
        }
        let close = match &mut self.0 {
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
            self.0 = Screen::First;
            ui.ctx().request_discard("Return to saved drills");
        }
        true
    }
}

fn resume(entry: Entry, stop: &AtomicBool) -> Result<Game, String> {
    if !Book::load()?.entries().contains(&entry) {
        return Err("This drill changed. Return to Saved drills and choose it again.".into());
    }
    let ex = &entry.exercise;
    let restored = ex.recover(8, stop)?.ok_or("Stopped.")?;
    let board = ex.bookmark.board()[..3].try_into().unwrap();
    let mut round = ex.questions.last().unwrap().round;
    let study = restored.study;
    let n = restored.answers.len();
    let hand = if n == ex.questions.len() && n < Exercise::SIZE {
        round = round.checked_add(1).ok_or("No draws left in this set.")?;
        study
            .practice_at(ex.bookmark.decisions(), round, None, stop)?
            .ok_or("Stopped.")?
    } else {
        restored.current
    };
    let drill = Drill::resumed(entry, round, hand, &restored.answers);
    Ok(Game {
        drill,
        board,
        study,
    })
}
