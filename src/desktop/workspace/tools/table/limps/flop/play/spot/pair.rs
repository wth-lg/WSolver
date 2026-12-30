//! This is a separate exercise. The deck never uses simulated opponents.
use super::{combo_index, key};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Picker {
    chosen: Vec<u8>,
    cursor: Option<u8>,
}
pub(super) enum Edit {
    Wait,
    Back,
    Use(u16),
}
impl Picker {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        area: Rect,
        board: &[u8],
        example: [u8; 2],
    ) -> Edit {
        heading(ui, row.left_center(), "Choose your cards", 19., TEXT);
        if button(
            ui,
            row.with_min_x(row.right() - 148.),
            "Back to drill",
            None,
        ) || key(ui, Key::Escape)
        {
            return Edit::Back;
        }
        if button(
            ui,
            rect(row.right() - 281., row.top(), 125., row.height()),
            "Clear pair",
            None,
        ) || key(ui, Key::Backspace)
        {
            self.chosen.clear();
        }
        if !example.iter().any(|v| board.contains(v))
            && (button(
                ui,
                rect(row.right() - 457., row.top(), 168., row.height()),
                "Use study hand",
                Some(BLUE),
            ) || key(ui, Key::U))
        {
            self.chosen = example.to_vec();
        }
        panel(ui, area);
        let b = area.shrink(18.);
        let grid = b.with_min_y(b.top() + 92.).with_max_y(b.bottom() - 78.);
        let pitch = vec2(grid.width() / 13., grid.height() / 4.);
        let h = (pitch.y - 12.).min(pitch.x * 1.12).min(94.);
        let value = |i: u8| (12 - i % 13) * 4 + i / 13;
        for (k, step) in [
            (Key::ArrowRight, 1),
            (Key::ArrowLeft, 51),
            (Key::ArrowDown, 13),
            (Key::ArrowUp, 39),
        ] {
            if key(ui, k) {
                let mut i = self.cursor.map_or(0, |i| (i + step) % 52);
                for _ in 0..52 {
                    if !board.contains(&value(i)) {
                        self.cursor = Some(i);
                        break;
                    }
                    i = (i + step) % 52;
                }
            }
        }
        for i in 0u8..52 {
            let v = value(i);
            let pos = grid.min
                + vec2(
                    (f32::from(i % 13) + 0.5) * pitch.x,
                    (f32::from(i / 13) + 0.5) * pitch.y,
                );
            let face = Rect::from_center_size(pos, vec2(h * 0.77, h));
            card(ui, face, v);
            if board.contains(&v) {
                ui.painter()
                    .rect_filled(face.expand(1.), 7, Color32::from_black_alpha(164));
                continue;
            }
            let response = hit(ui, face.expand(2.), ("private card", v));
            let on = self.chosen.contains(&v);
            response.widget_info(|| {
                WidgetInfo::selected(Role::Button, response.enabled(), on, card_names(&[v]))
            });
            if on || response.hovered() || response.has_focus() {
                outline(ui, face.expand(4.), 9, if on { MINT } else { TEXT });
            }
            if self.cursor == Some(i) {
                outline(ui, face.expand(6.), 9, GOLD);
            }
            if response.clicked() || self.cursor == Some(i) && key(ui, Key::Space) {
                self.cursor = Some(i);
                if on {
                    self.chosen.retain(|&x| v != x);
                } else {
                    if self.chosen.len() == 2 {
                        self.chosen.remove(0);
                    }
                    self.chosen.push(v);
                }
                ui.ctx().request_discard("Show the chosen hand");
            }
        }

        for (i, &v) in board.iter().enumerate() {
            card(
                ui,
                rect(b.left() + i as f32 * 54., b.top() + 5., 48., 67.),
                v,
            );
        }
        for i in 0..2 {
            let slot = rect(b.right() - 122. + i as f32 * 62., b.top(), 54., 76.);
            if let Some(&v) = self.chosen.get(i) {
                card(ui, slot, v);
            } else {
                outline(ui, slot, 8, LINE);
                ui.painter()
                    .text(slot.center(), Align2::CENTER_CENTER, "?", bold(22.), MUTED);
            }
        }
        let message = match self.chosen.len() {
            0 => "Pick two cards from the deck",
            1 => "Pick one more card",
            _ => "Ready to practice",
        };
        let focus = b.min + vec2(293., 0.);
        heading(ui, focus + vec2(0., 20.), message, 19., TEXT);
        let cue = self.cursor.map_or_else(
            || "Use the arrows and Space, or click a card".to_owned(),
            |i| format!("{}   ·   Space to toggle", card_names(&[value(i)])),
        );
        label(ui, focus + vec2(0., 53.), &cue, 15., MUTED);
        let note = "A third card replaces your first pick. This hand stays outside your set. Opponents draw again to match your cards and the public actions.";
        paragraph(
            ui,
            rect(b.left(), grid.bottom() + 18., b.width() - 201., 61.),
            note,
            MUTED,
        );
        let chosen = if self.chosen.is_empty() {
            "0 chosen".to_owned()
        } else {
            format!("{} chosen. {}", self.chosen.len(), card_names(&self.chosen))
        };
        readout(ui, b.with_max_y(grid.top()), "practice two cards", || {
            format!(
                "{message}. Board {}. {} cards available. {chosen}. {cue}. {note}",
                card_names(board),
                52 - board.len()
            )
        });
        if let &[a, z] = self.chosen.as_slice()
            && (button(
                ui,
                rect(b.right() - 178., b.bottom() - 53., 178., 53.),
                "Practice this pair",
                Some(MINT),
            ) || key(ui, Key::Enter))
        {
            return Edit::Use(combo_index(a, z) as u16);
        }
        Edit::Wait
    }
}
