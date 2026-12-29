mod counts;
mod deck;
use super::*;
use chop_solver::cards::{Card, card_name};
pub(super) use counts::Stats;
use std::collections::VecDeque;

pub(super) enum Done {
    Close,
    Use(String),
}

pub(super) struct Picker {
    original: Option<Vec<Card>>,
    cards: Vec<Card>,
    replacement: Option<usize>,
    undo: VecDeque<Vec<Card>>,
    cursor: usize,
    mouse: bool,
    ranges: Box<counts::Panel>,
    focus: bool,
    notice: Option<&'static str>,
}

impl Picker {
    pub fn new(study: &Study) -> Self {
        let board = &study.board;
        let original = (board.len() <= 64)
            .then(|| parse_board(board).ok())
            .flatten()
            .filter(|c| c.len() <= 5);
        Self {
            cards: original.clone().unwrap_or_default(),
            original,
            replacement: None,
            undo: VecDeque::new(),
            cursor: 0,
            mouse: false,
            ranges: Box::new(counts::Panel::new(study)),
            focus: true,
            notice: None,
        }
    }

    fn target(&self) -> Option<usize> {
        self.replacement
            .or_else(|| (self.cards.len() < 5).then_some(self.cards.len()))
    }

    fn save(&mut self) {
        if self.undo.len() == 64 {
            self.undo.pop_front();
        }
        self.undo.push_back(self.cards.clone());
        self.replacement = None;
        self.notice = None;
    }

    fn pick(&mut self, card: Card) {
        if self.cards.contains(&card) {
            self.notice = Some("That card is already on the board. Choose a different card.");
        } else if let Some(i) = self.target() {
            self.save();
            if i == self.cards.len() {
                self.cards.push(card);
            } else {
                self.cards[i] = card;
            }
        } else {
            self.notice = Some("The board is full. Select a card above to replace it.");
        }
    }

    fn slots(&mut self, ui: &Ui, r: Rect) {
        for (i, street) in ["Flop 1", "Flop 2", "Flop 3", "Turn", "River"]
            .into_iter()
            .enumerate()
        {
            let x = r.center().x + (i as f32 - 2.) * 78.;
            let tile = rect(x - 29., r.top() + 20., 58., 80.);
            let target = Some(i) == self.target();
            ui.painter().text(
                pos2(x, r.top() + 4.),
                Align2::CENTER_CENTER,
                street,
                bold(13.),
                if target { MINT } else { MUTED },
            );
            if let Some(&c) = self.cards.get(i) {
                card(ui, tile, c);
                let b = hit(ui, tile, ("board slot", i));
                b.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        true,
                        target,
                        format!("Replace {street}, {}", card_names(&[c])),
                    )
                });
                if b.has_focus() || b.hovered() {
                    outline(ui, tile.expand(5.), 9, TEXT);
                }
                if b.clicked() {
                    self.replacement = (!target).then_some(i);
                    self.focus = true;
                    self.notice = None;
                    ui.ctx().request_discard("Replace a card");
                }
            } else {
                ui.painter().rect_filled(tile, 7, WELL);
                if target {
                    ui.painter()
                        .text(tile.center(), Align2::CENTER_CENTER, "+", bold(24.), MINT);
                }
                outline(ui, tile, 7, LINE);
            }
            if target {
                ui.painter().rect_stroke(
                    tile.expand(3.),
                    9,
                    Stroke::new(2., MINT),
                    StrokeKind::Inside,
                );
            }
        }
    }

    fn tools(&mut self, ui: &Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let w = (r.width() - 10.) / 2.;
        let n = self.cards.len();
        let title = match self.replacement {
            Some(i) => format!("Replace {}", card_name(self.cards[i])),
            None => match n {
                0..=2 => "Choose the flop",
                3 => "Choose the turn",
                4 => "Choose the river",
                _ => "Five cards dealt",
            }
            .into(),
        };
        heading(ui, pos2(x, y + 13.), &title, 20., TEXT);
        let hint = if self.original.is_none() && n == 0 {
            "The typed board could not be read. Choose new cards or cancel to keep the original text."
        } else if self.replacement.is_some() {
            "Pick an unused card below. Select the same board slot again to stop replacing."
        } else if n == 5 {
            "Select any board card to replace it. Remove the last card to go back a street."
        } else {
            "Pick unused cards in deal order. Select a card on the board to replace it."
        };
        let area = rect(x, y + 39., r.width(), 67.);
        paragraph(ui, area, hint, MUTED);
        readout(ui, area, "board instructions", || {
            format!("{title}. {hint}")
        });
        let name = if self.replacement.is_some() {
            "Random card"
        } else {
            match n {
                0..=2 => "Deal flop",
                3 => "Deal turn",
                4 => "Deal river",
                _ => "New river",
            }
        };
        if button(ui, rect(x, y + 116., w, 36.), name, None) {
            if self.replacement.is_some() {
                self.pick(crate::desktop::editor::unused(&self.cards).next().unwrap());
            } else {
                self.save();
                crate::desktop::editor::deal(&mut self.cards);
            }
            ui.ctx().request_discard("Deal next street");
        }
        if !self.undo.is_empty()
            && (button(ui, rect(x + w + 10., y + 116., w, 36.), "Undo", None)
                || ui.memory(|m| m.allows_interaction(ui.layer_id()))
                    && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)))
        {
            self.cards = self.undo.pop_back().unwrap();
            self.notice = None;
            self.replacement = None;
            ui.ctx().request_discard("Undo board edit");
        }
        if n > 0 {
            if button(ui, rect(x, y + 163., w, 36.), "Remove last", None) {
                self.save();
                self.cards.pop();
                ui.ctx().request_discard("Remove last board card");
            }
            if button(ui, rect(x + w + 10., y + 163., w, 36.), "Clear board", None) {
                self.save();
                self.cards.clear();
                ui.ctx().request_discard("Clear board");
            }
        }
    }

    pub fn show(&mut self, ui: &Ui, body: Rect, gap: f32) -> Option<Done> {
        let side = body.with_min_x(body.right() - (body.width() * 0.31).clamp(315., 400.));
        let main = body.with_max_x(side.left() - gap);
        panel(ui, main);
        panel(ui, side);
        let r = main.shrink(18.);
        let tools = side.shrink(18.);
        heading(
            ui,
            r.left_top() + vec2(0., 13.),
            "Community cards",
            22.,
            TEXT,
        );
        right(
            ui,
            r.right_top() + vec2(0., 14.),
            format!("{} of 5", self.cards.len()),
            14.,
            MUTED,
        );
        self.slots(ui, r.with_min_y(r.top() + 48.));
        let candidate = self.deck(ui, r.with_min_y(r.top() + 204.));
        let hint = self
            .notice
            .unwrap_or("Use the arrow keys to move between cards and Return to choose.");
        let line = rect(r.left(), r.top() + 170., r.width(), 26.);
        label(
            ui,
            line.left_center(),
            hint,
            14.,
            if self.notice.is_some() { GOLD } else { MUTED },
        );
        readout(ui, line, "deck hint", || hint.to_owned());
        self.tools(ui, tools);
        let position = self.replacement;
        self.ranges.show(
            ui,
            tools
                .with_min_y(tools.top() + 219.)
                .with_max_y(tools.bottom() - 58.),
            &self.cards,
            position,
            candidate,
        );
        let row = tools.with_min_y(tools.bottom() - 42.);
        if button(ui, row.with_max_x(row.left() + 103.), "Cancel", None)
            || ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return Some(Done::Close);
        }
        if self.cards.len() >= 3
            && button(
                ui,
                row.with_min_x(row.left() + 114.),
                "Use board",
                Some(MINT),
            )
        {
            if self.original.as_ref() == Some(&self.cards) {
                return Some(Done::Close);
            }
            return Some(Done::Use(
                self.cards
                    .iter()
                    .copied()
                    .map(card_name)
                    .collect::<Vec<_>>()
                    .join(" "),
            ));
        }
        None
    }
}
