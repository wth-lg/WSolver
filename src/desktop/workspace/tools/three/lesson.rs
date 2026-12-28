//! A fixed three-seat example, independent of the editable solver draft.
mod solve;
mod table;

use crate::desktop::paint::*;
use eframe::egui::*;
use solve::{Book, Settings, Worker};
use wsolver::three::{Card, parse_card};

pub(super) const TITLE: &str = "Side-pot lesson";

#[derive(Default, Clone, Copy, PartialEq)]
enum View {
    #[default]
    Closed,
    Decision,
    Deck,
    Played(usize),
}

#[derive(Default)]
pub(super) struct Lesson {
    view: View,
    river: Card,
    settings: Settings,
    worker: Option<Worker>,
    result: Option<Result<Book, String>>,
}

impl Lesson {
    pub fn open(&mut self, ui: &Ui) {
        self.settings = Settings::default();
        self.river = parse_card("Qs").expect("queen of spades");
        self.view = View::Decision;
        focus(ui, "Back to solver");
    }

    pub fn busy(&self) -> bool {
        self.worker.is_some()
    }

    fn clear(&mut self) {
        if let Some(worker) = &self.worker {
            worker.cancel();
        }
        self.result = None;
    }

    pub fn show(&mut self, ui: &Ui, body: Rect, gap: f32, available: bool) -> bool {
        if let Some(result) = Worker::poll(&mut self.worker) {
            self.result = Some(result);
        }
        if self.worker.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(12));
        }
        if self.view == View::Closed {
            return false;
        }
        let top = body.with_max_y(body.top() + 52.);
        panel(ui, top);
        let y = top.top() + 9.;
        let exit = button(
            ui,
            rect(top.left() + 10., y, 132., 34.),
            "Back to solver",
            None,
        );
        let escape = ui.is_enabled()
            && !Popup::is_any_open(ui.ctx())
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if exit || (escape && self.view == View::Decision) {
            self.clear();
            self.view = View::Closed;
            focus(ui, TITLE);
            return true;
        }
        heading(ui, top.left_center() + vec2(162., 0.), TITLE, 19., TEXT);
        let previous = self.settings;
        let mut x = top.right() - 416.;
        for (name, active, which) in [
            ("Stock", !previous.plus, 0),
            ("DCFR+", previous.plus, 1),
            ("1 round", !previous.long, 2),
            ("128 rounds", previous.long, 3),
        ] {
            if button(ui, rect(x, y, 94., 34.), name, active.then_some(MINT)) {
                if which < 2 {
                    self.settings.plus = which == 1;
                } else {
                    self.settings.long = which == 3;
                }
            }
            x += if which == 1 { 112. } else { 100. };
        }
        if self.settings != previous {
            self.clear();
            self.view = View::Decision;
        }
        let area = body.with_min_y(top.bottom() + gap);
        let Some(result) = &self.result else {
            if available && self.worker.is_none() {
                match Worker::start(self.settings) {
                    Ok(job) => self.worker = Some(job),
                    Err(e) => self.result = Some(Err(e)),
                }
                ui.ctx().request_repaint();
            }
            let message = if available {
                "Training and pricing rivers on one worker…"
            } else {
                "Waiting for the three-way solve…"
            };
            label(ui, area.min + vec2(16., 26.), message, 16., TEXT);
            readout(ui, area, "status", || message.into());
            return true;
        };
        match result {
            Err(e) => {
                paragraph(ui, area.shrink(16.), e, CORAL);
                readout(ui, area, "error", || e.clone());
            }
            Ok(book) => {
                let left = area.with_max_x(area.left() + area.width() * 0.57);
                table::summary(ui, area.with_min_x(left.right() + gap), book, gap);
                panel(ui, left);
                let r = left.shrink(20.);
                if self.view == View::Deck {
                    if let Some(card) = table::deck(ui, r, book, self.river) {
                        self.river = card;
                        self.view = View::Decision;
                        focus(ui, "Change river");
                    }
                } else if let Some(next) = table::decision(ui, r, book, self.river, self.view) {
                    self.view = next;
                }
                if escape && self.view != View::Decision {
                    self.view = View::Decision;
                    focus(ui, "Change river");
                }
            }
        }
        true
    }
}

fn focus(ui: &Ui, key: impl AsIdSalt) {
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(key)));
    ui.ctx().request_discard("Navigate side-pot lesson");
}
