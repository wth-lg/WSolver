use super::*;
use chop_solver::cards::Card;
pub(super) fn select(ui: &Ui, grid: Rect, used: &[Card], hand: &[Card; 2]) -> Option<Card> {
    let mut selected = None;
    for (c, cell, face) in faces(grid) {
        if used.contains(&c) || hand.contains(&c) {
            ui.painter().rect_filled(face, 7, WELL);
            let used = if used.contains(&c) {
                if used.len() == 3 { "Flop" } else { "Out" }
            } else {
                "Hand"
            };
            ui.painter()
                .text(face.center(), Align2::CENTER_CENTER, used, bold(11.), MUTED);
            continue;
        }
        let item = hit(ui, cell, ("deal", c));
        item.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("Deal {}", card_names(&[c])))
        });
        let hot = item.has_focus() || item.hovered();
        let face = if hot {
            face.translate(vec2(0., -3.))
        } else {
            face
        };
        if hot {
            outline(ui, face.expand(3.), 9, MINT);
        }
        card(ui, face, c);
        if item.clicked() {
            selected = Some(c);
        }
    }
    selected
}

pub(super) fn faces(grid: Rect) -> impl Iterator<Item = (Card, Rect, Rect)> {
    let dx = (grid.width() + 6.) / 13.;
    let dy = (grid.height() + 8.) / 4.;
    [3u8, 2, 1, 0]
        .into_iter()
        .enumerate()
        .flat_map(move |(i, suit)| {
            (0..13u8).map(move |j| {
                let c = 4 * (12 - j) + suit;
                let cell = rect(
                    grid.left() + dx * f32::from(j),
                    grid.top() + dy * i as f32,
                    dx - 6.,
                    dy - 8.,
                );
                let h = cell.height().min(cell.width() * 1.48);
                let face =
                    Rect::from_center_size(cell.center(), vec2(cell.width().min(h * 0.86), h));
                (c, cell, face)
            })
        })
}
