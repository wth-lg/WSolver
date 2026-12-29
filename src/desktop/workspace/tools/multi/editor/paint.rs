mod grid;
mod suits;

use super::super::matrix::Matrix;
use super::*;
use crate::desktop::model::class;
use chop_solver::{cards::Card, equity::combo_cards};
use std::collections::VecDeque;
use wsolver::{
    table::heads_up::{CLASSES, class_index},
    three::physical::range::{self, Weights},
};

pub(super) enum Finish {
    Close,
    Use(String),
}

pub(super) struct Draft {
    pub seat: usize,
    board: Vec<Card>,
    live: [Vec<usize>; CLASSES],
    original: Box<Weights>,
    weights: Box<Weights>,
    undo: VecDeque<Box<Weights>>,
    brush: u8,
    selected: usize,
    focus: bool,
    suits: bool,
    stroke: Option<grid::Stroke>,
    error: Option<String>,
}

impl Draft {
    pub fn new(s: &Study, seat: usize) -> Result<Self, String> {
        let bad = "Add three to five different board cards before painting a range.";
        if s.board.len() > 64 {
            return Err(bad.into());
        }
        let board = parse_board(&s.board).map_err(|_| bad)?;
        if !(3..=5).contains(&board.len()) {
            return Err(bad.into());
        }
        let weights = Box::new(range::read(&s.ranges[seat]).map_err(|_|format!(
            "Check Seat {} before painting. Try AA, AKs:0.5 or one hand like AhKh. Leave it empty to start fresh.",seat+1
        ))?);
        let mut live: [Vec<usize>; CLASSES] = std::array::from_fn(|_| Vec::new());
        for i in 0..weights.len() {
            if combo_cards(i).iter().all(|c| !board.contains(c)) {
                live[class_index(i).unwrap()].push(i);
            }
        }
        let selected = live
            .iter()
            .position(|ids| ids.iter().any(|&k| weights[k] > 0.))
            .unwrap_or_else(|| live.iter().position(|ids| !ids.is_empty()).unwrap());
        Ok(Self {
            seat,
            board,
            live,
            original: weights.clone(),
            weights,
            undo: VecDeque::new(),
            brush: 100,
            selected,
            focus: true,
            suits: false,
            stroke: None,
            error: None,
        })
    }

    fn update(&mut self, ids: impl Iterator<Item = usize>, percent: u8) {
        let weight = f32::from(percent) / 100.;
        let mut saved = self.stroke.as_ref().is_some_and(|s| s.saved);
        for k in ids {
            if self.weights[k] == weight {
                continue;
            }
            if !saved {
                if self.undo.len() == 64 {
                    self.undo.pop_front();
                }
                self.undo.push_back(self.weights.clone());
                saved = true;
            }
            self.weights[k] = weight;
        }
        if let Some(stroke) = &mut self.stroke {
            stroke.saved = saved;
        }
        self.error = None;
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> Option<Finish> {
        let left = body.with_max_x(body.left() + (body.width() * 0.545).min(765.));
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let left = left.shrink(16.);
        let title = format!("Seat {} starting hands", self.seat + 1);
        let matrix = Matrix::new(ui, left, &title, &self.board);
        self.grid(ui, &matrix);
        let foot = left.with_min_y(left.bottom() - 20.);
        let hint = if self.suits {
            "Choose a square, then set individual hands on the right."
        } else {
            "Drag to paint   ·   Right-drag to erase   ·   Arrows and Return"
        };
        label(ui, foot.left_center(), hint, 14., MUTED);
        readout(ui, foot, "instructions", || hint.into());

        let r = right_panel.shrink(18.);
        let row = |dy, h| rect(r.left(), r.top() + dy, r.width(), h);
        heading(
            ui,
            row(0., 30.).left_center(),
            if self.suits {
                "Edit suits"
            } else {
                "Paint range"
            },
            22.,
            TEXT,
        );
        let cancel = button(
            ui,
            row(0., 34.).with_min_x(r.right() - 100.),
            if self.suits { "Done" } else { "Cancel" },
            None,
        );
        let active = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if cancel || active && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.suits {
                self.switch_mode(ui);
                return None;
            }
            return Some(Finish::Close);
        }
        label(
            ui,
            row(48., 21.).left_center(),
            if self.suits {
                "Pick a weight, then choose the cards."
            } else {
                "How often is each hand included?"
            },
            15.,
            MUTED,
        );
        let width = (r.width() - 24.) / 5.;
        for (i, p) in [0, 25, 50, 75, 100].into_iter().enumerate() {
            let b = rect(
                r.left() + i as f32 * (width + 6.),
                r.top() + 79.,
                width,
                38.,
            );
            let selected = p == self.brush;
            let title = if p == 0 {
                "Erase".into()
            } else {
                format!("{p}%")
            };
            let res = button_response(
                ui,
                b,
                &title,
                selected.then_some(if p == 0 { CORAL } else { MINT }),
            );
            res.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, selected, format!("Paint {title}"))
            });
            if res.clicked() {
                self.brush = p;
            }
        }
        let third = (r.width() - 16.) / 3.;
        let action = |i: f32| rect(r.left() + i * (third + 8.), r.top() + 132., third, 34.);
        if self.suits {
            let title = format!(
                "{}   ·   {} live",
                class(self.selected),
                self.live[self.selected].len()
            );
            heading(ui, action(0.).left_center(), &title, 17., TEXT);
            readout(
                ui,
                action(0.).with_max_x(action(1.).right()),
                "live",
                || title.clone(),
            );
        } else {
            for (i, title, p) in [(0., "Fill live", 100), (1., "Clear live", 0)] {
                if button(ui, action(i), title, None) {
                    let ids = self.live.iter().flatten().copied().collect::<Vec<_>>();
                    self.update(ids.into_iter(), p);
                }
            }
        }
        if !self.undo.is_empty()
            && (button(ui, action(2.), "Undo", None)
                || active && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)))
        {
            self.weights = self.undo.pop_back().unwrap();
            self.error = None;
        }

        if self.suits {
            self.show_suits(ui, r.with_min_y(r.top() + 180.));
            return None;
        }
        let count = self
            .live
            .iter()
            .flatten()
            .filter(|&&k| self.weights[k] > 0.)
            .count();
        let possible: usize = self.live.iter().map(Vec::len).sum();
        let total: f64 = self
            .live
            .iter()
            .flatten()
            .map(|&k| f64::from(self.weights[k]))
            .sum();
        let title = format!("{count} of {possible} live hands");
        let stats = format!(
            "{total:.2} weighted   ·   {:.2}% of all hands",
            100. * total / possible as f64
        );
        let band = row(189., 9.);
        ui.painter().rect_filled(band, 4, WELL);
        if total > 0. {
            ui.painter().rect_filled(
                band.with_max_x(r.left() + r.width() * (total / possible as f64) as f32),
                4,
                MINT,
            );
        }
        heading(ui, row(213., 23.).left_center(), &title, 18., TEXT);
        label(ui, row(242., 24.).left_center(), &stats, 15., MUTED);
        readout(ui, row(203., 63.), "range count", || {
            format!("{title}. {stats}")
        });

        let key = class(self.selected);
        let ids = &self.live[self.selected];
        let n = ids.iter().filter(|&&k| self.weights[k] > 0.).count();
        let desc = if ids.is_empty() {
            format!("{key}   ·   Board blocked")
        } else {
            format!("{key}   ·   {n} of {} included", ids.len())
        };
        heading(ui, row(288., 26.).left_center(), &desc, 17., BLUE);
        readout(ui, row(288., 26.), "class", || desc.clone());
        if button(
            ui,
            row(282., 38.).with_min_x(r.right() - 110.),
            "Edit suits",
            None,
        ) {
            self.switch_mode(ui);
        }
        let message = r.with_min_y(r.top() + 332.).with_max_y(r.bottom() - 60.);
        let note=self.error.as_deref().unwrap_or("A half-weight hand counts as 0.5. Only hands that fit this board change. The other hands keep their weights.");
        paragraph(
            ui,
            message,
            note,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        readout(ui, message, "note", || note.into());
        if button(ui, r.with_min_y(r.bottom() - 44.), "Use range", Some(MINT)) {
            if count == 0 {
                self.error =
                    Some("Add a hand that fits this board before using this range.".into());
            } else if self.original == self.weights {
                return Some(Finish::Close);
            } else {
                match range::write(&self.weights) {
                    Ok(text) => return Some(Finish::Use(text)),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        None
    }
}
