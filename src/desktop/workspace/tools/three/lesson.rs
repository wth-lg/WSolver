//! A fixed three-seat example, independent of the editable solver draft.
mod solve;
pub(super) mod table;

use super::worker::Worker;
use crate::desktop::paint::*;
use eframe::egui::*;
use solve::{Book, Settings};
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
    escaping: bool,
    river: Card,
    settings: Settings,
    worker: Option<Worker<Book>>,
    result: Option<Result<Book, String>>,
}

impl Lesson {
    pub fn open(&mut self, ui: &Ui) {
        self.escaping = false;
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
        // egui clears focus on every Escape repeat. Return on release so
        // the destination keeps focus, and ignore a press owned by a modal.
        let enabled = ui.is_enabled()
            && !Popup::is_any_open(ui.ctx())
            && ui.memory(|m| m.allows_interaction(ui.layer_id()));
        self.escaping |= enabled
            && !repeating(ui)
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let escape = self.escaping && enabled && ui.input(|i| i.key_released(Key::Escape));
        self.escaping &= enabled && ui.input(|i| i.key_down(Key::Escape));
        if (exit && !repeating(ui)) || (escape && self.view == View::Decision) {
            self.clear();
            self.view = View::Closed;
            focus(ui, TITLE);
            return true;
        }
        heading(ui, top.left_center() + vec2(162., 0.), TITLE, 19., TEXT);
        let previous = self.settings;
        let mut x = top.right() - 416.;
        let caption = if previous.long {
            "Trained average"
        } else {
            "Uniform start"
        };
        right(
            ui,
            pos2(x - 20., top.center().y),
            format!("{caption}  ·  1 worker"),
            14.,
            MUTED,
        );
        for (field, first, second) in [
            (&mut self.settings.plus, "Stock", "DCFR+"),
            (&mut self.settings.long, "1 round", "128 rounds"),
        ] {
            for (value, name) in [(false, first), (true, second)] {
                let selected = *field == value;
                let b = button_response(ui, rect(x, y, 94., 34.), name, selected.then_some(MINT));
                b.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, name)
                });
                if b.clicked() {
                    *field = value;
                }
                x += 100.;
            }
            x += 12.;
        }
        if self.settings != previous {
            ui.ctx()
                .request_discard("Update three-way training settings");
            self.clear();
            self.view = View::Decision;
        }
        let area = body.with_min_y(top.bottom() + gap);
        let Some(result) = &self.result else {
            if available && self.worker.is_none() {
                let settings = self.settings;
                match Worker::start(move |stop| settings.solve(stop)) {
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

// A held key can otherwise activate the next screen’s newly focused control.
pub(super) fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space | Key::Escape,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}
