//! A river table using the lesson's own board and pocket queens.
use super::*;

pub(super) fn draw(ui: &Ui, area: Rect) {
    let p = ui.painter();
    let (board, queens) = library::first::cards();
    let w = area.width().min(area.height());
    let h = area.height().min(w * 1.22);
    let center = area.center();
    let table = Rect::from_center_size(center, vec2(w, h));
    let curve = (w * 0.4) as u8;
    p.rect_filled(table.translate(vec2(0., 5.)), curve, rgb(10, 24, 32));
    p.rect_filled(table, curve, rgb(26, 55, 62));
    outline(ui, table, curve, rgb(49, 83, 90));
    let felt = table.shrink(10.);
    p.rect_filled(felt, curve.saturating_sub(10), rgb(18, 76, 73));
    outline(ui, felt, curve.saturating_sub(10), rgb(11, 42, 47));
    outline(
        ui,
        felt.shrink(7.),
        curve.saturating_sub(17),
        rgb(44, 105, 97),
    );

    let at = |x: f32, y: f32| center + vec2(x * w, y * h);
    for side in [-1., 1.] {
        let back = Rect::from_center_size(at(side * 0.072, -0.33), vec2(w * 0.126, w * 0.17));
        p.rect_filled(back, 5, rgb(190, 211, 227));
        p.rect_filled(back.shrink(2.), 4, rgb(36, 67, 104));
        let d = w * 0.013;
        for row in -2..=2 {
            for col in -1..=1 {
                let c = back.center() + vec2(col as f32 * d * 2.7, row as f32 * d * 2.4);
                p.add(Shape::convex_polygon(
                    vec![
                        c - vec2(d, 0.),
                        c - vec2(0., d),
                        c + vec2(d, 0.),
                        c + vec2(0., d),
                    ],
                    rgb(73, 112, 151),
                    Stroke::NONE,
                ));
            }
        }
    }

    let pot = at(0., -0.165);
    let bar = Rect::from_center_size(pot, vec2(134., 32.));
    p.rect_filled(bar, 16, rgb(12, 52, 54));
    for (offset, height, color) in [(-43., 3, GOLD), (-29., 2, CORAL)] {
        for i in 0..height {
            let c = pot + vec2(offset, 6. - i as f32 * 4.);
            p.add(Shape::ellipse_filled(c + vec2(0., 2.), vec2(10., 5.), INK));
            p.add(Shape::ellipse_filled(c, vec2(10., 5.), color));
            p.add(Shape::ellipse_stroke(c, vec2(6., 3.), Stroke::new(1., INK)));
        }
    }
    heading(ui, pot - vec2(12., 0.), "Pot 20 bb", 15., TEXT);
    for (i, &c) in board.iter().enumerate() {
        let slot =
            Rect::from_center_size(at((i as f32 - 2.) * 0.17, 0.01), vec2(w * 0.148, w * 0.20));
        card(ui, slot, c);
    }
    for (i, c) in queens.into_iter().enumerate() {
        let slot =
            Rect::from_center_size(at((i as f32 - 0.5) * 0.2, 0.26), vec2(w * 0.178, w * 0.233));
        card(ui, slot, c);
    }
    p.text(
        at(0., 0.422),
        Align2::CENTER_CENTER,
        "10 bb to call",
        bold(15.),
        MINT,
    );
}
