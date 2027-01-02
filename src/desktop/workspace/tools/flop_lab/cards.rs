use super::*;
use crate::desktop::workspace::tools::deck;
use chop_solver::cards::Card;

const SLOTS: [&str; 5] = [
    "First flop card",
    "Second flop card",
    "Third flop card",
    "First hand card",
    "Second hand card",
];

pub(super) struct Selection {
    cards: [Card; 5],
    slot: usize,
}

impl Selection {
    pub(super) fn from_study(s: &FlopStudy) -> Self {
        let [a, b, c] = s.source.board[..] else {
            unreachable!("flop board")
        };
        let [h, k] = s.source.example;
        Self {
            cards: [a, b, c, h, k],
            slot: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect, turns: &[u8]) -> Option<bool> {
        heading(ui, head.left_center(), "Edit flop cards", 20., TEXT);
        let cancel = head
            .with_min_x(head.right() - 330.)
            .with_max_x(head.right() - 170.);
        if button(ui, cancel, "Cancel", None) || key(ui, Key::Escape) {
            return Some(false);
        }
        if button(
            ui,
            head.with_min_x(head.right() - 160.),
            "Use cards",
            Some(MINT),
        ) {
            return Some(true);
        }
        panel(ui, area);
        let b = area.shrink(18.);
        let h = (b.height() * 0.18).clamp(74., 124.);
        let w = h * 0.73;
        let y = b.top() + 35.;
        let x = b.left() + 15.;
        let offset = |i: usize| x + i as f32 * (w + 11.) + (i / 3) as f32 * 35.;
        let top = b.with_max_y(y + h + 15.);
        ui.painter().rect_filled(top, 11, rgb(16, 51, 52));
        for (i, name) in [(0, "FLOP"), (3, "YOUR HAND")] {
            heading(ui, pos2(offset(i), y - 18.), name, 13., MINT);
        }
        if key(ui, Key::ArrowLeft) {
            self.slot = (self.slot + 4) % 5;
        }
        if key(ui, Key::ArrowRight) {
            self.slot = (self.slot + 1) % 5;
        }
        for (i, &c) in self.cards.iter().enumerate() {
            let r = rect(offset(i), y, w, h);
            let item = hit(ui, r, ("flop slot", i));
            if item.clicked() {
                self.slot = i;
                ui.ctx().request_discard("Change the selected card");
            }
            let selected = self.slot == i;
            if selected || item.hovered() || item.has_focus() {
                outline(ui, r.expand(4.), 10, if selected { MINT } else { TEXT });
            }
            card(ui, r, c);
            item.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("{}. {}. Selected {selected}", SLOTS[i], card_names(&[c])),
                )
            });
        }
        let prompt = pos2(offset(4) + w + 39., y + h * 0.5);
        heading(ui, prompt - vec2(0., 16.), SLOTS[self.slot], 19., MINT);
        label(
            ui,
            prompt + vec2(0., 15.),
            "Pick a replacement below.",
            15.,
            TEXT,
        );
        let text = if self.slot < 3 && !turns.is_empty() {
            "Cards in the selected turn set are reserved. Move left or right to change the card above."
        } else {
            "Use the arrow keys or choose a card above. Your example hand never changes either player's range."
        };
        label(ui, pos2(b.left(), top.bottom() + 26.), text, 14., MUTED);
        readout(ui, top, "flop card editor", || {
            format!("{}. Pick a replacement below. {text}", SLOTS[self.slot])
        });
        let grid = b.with_min_y(top.bottom() + 52.);
        let [a, b, c, h, k] = self.cards;
        let mut used = vec![a, b, c];
        if self.slot < 3 {
            used.extend(turns)
        }
        if let Some(c) = deck::select(ui, grid, &used, &[h, k]) {
            self.cards[self.slot] = c;
            self.slot = (self.slot + 1) % 5;
            ui.ctx().request_discard("Choose a replacement");
        }
        None
    }
    pub(super) fn apply(self, mut d: FlopStudy) -> Result<felt::Snapshot, String> {
        d.source.board.copy_from_slice(&self.cards[..3]);
        d.source.example = [self.cards[3], self.cards[4]];
        felt::Snapshot::new(d)
    }
}
