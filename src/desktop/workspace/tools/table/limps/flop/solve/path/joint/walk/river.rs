use super::super::super::deck::card_at;
use super::key;
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Picker {
    selected: Option<u8>,
}

impl Picker {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        board: [u8; 4],
    ) -> Option<Option<u8>> {
        heading(ui, row.left_center(), "Pick the river", 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 154.), "Back to turn", None)
            || key(ui, Key::Escape)
        {
            return Some(None);
        }
        for (k, step) in [
            (Key::ArrowLeft, 51),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, 39),
            (Key::ArrowDown, 13),
        ] {
            if key(ui, k) {
                let (mut index, step) = self
                    .selected
                    .map_or((51, 1), |c| (c % 4 * 13 + 12 - c / 4, step));
                for _ in 0..52 {
                    index = (index + step) % 52;
                    let c = card_at(index);
                    if !board.contains(&c) {
                        self.selected = Some(c);
                        break;
                    }
                }
            }
        }
        panel(ui, area);
        let b = area.shrink(17.);
        let grid = b.with_min_y(b.top() + 89.).with_max_y(b.bottom() - 92.);
        let step = vec2(grid.width() / 13., grid.height() / 4.);
        let h = (step.y - 14.).min(115.).min(step.x * 1.08);
        for i in 0..52 {
            let center = grid.min
                + vec2(
                    step.x * (f32::from(i % 13) + 0.5),
                    step.y * (f32::from(i / 13) + 0.5),
                );
            let r = Rect::from_center_size(center, vec2(h * 0.73, h));
            let c = card_at(i);
            card(ui, r, c);
            if board.contains(&c) {
                ui.painter()
                    .rect_filled(r.expand(1.), 6, Color32::from_black_alpha(162));
                continue;
            }
            let response = hit(ui, r.expand(2.), ("river", c));
            let picked = self.selected == Some(c);
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    picked,
                    format!("River {}", card_names(&[c])),
                )
            });
            if picked || response.hovered() || response.has_focus() {
                outline(ui, r.expand(4.), 8, if picked { MINT } else { TEXT })
            }
            if response.clicked() {
                self.selected = Some(c);
                ui.ctx().request_discard("Preview the last card");
                return None;
            }
        }
        let rr = |i| rect(b.left() + 9. + i as f32 * 55., b.top() + 2., 48., 68.);
        for (i, c) in board.into_iter().enumerate() {
            card(ui, rr(i), c)
        }
        if let Some(c) = self.selected {
            card(ui, rr(4), c);
            outline(ui, rr(4).expand(3.), 7, MINT)
        } else {
            outline(ui, rr(4), 7, MUTED)
        }
        let caption = self.selected.map_or_else(
            || "48 rivers   ·   Which one will you study?".into(),
            |c| format!("Selected   ·   {}", card_names(&[c])),
        );
        let hint = "Click a card or use arrows. Press Return to see the next choice.";
        let info = grid
            .with_min_x(b.left() + 300.)
            .with_min_y(b.top())
            .with_max_y(grid.top() - 8.);
        heading(ui, info.min + vec2(0., 21.), &caption, 19., TEXT);
        label(ui, info.min + vec2(0., 54.), hint, 15., MUTED);
        readout(ui, info, "select final card", || {
            format!("Board {}. {caption}. {hint}", card_names(&board))
        });
        let note = "Only the board is reserved. If the river uses a card from an example, we’ll show another hand for that seat. The ranges stay the same as in the original solve.";
        let footer = b.with_min_y(grid.bottom() + 18.);
        let text = footer.with_max_x(footer.right() - 211.);
        paragraph(ui, text, note, MUTED);
        readout(ui, text, "example card", || note.into());
        if let Some(c) = self.selected
            && (button(
                ui,
                rect(b.right() - 184., footer.center().y - 24., 178., 48.),
                "See river",
                Some(MINT),
            ) || key(ui, Key::Enter))
        {
            return Some(Some(c));
        }
        None
    }
}
