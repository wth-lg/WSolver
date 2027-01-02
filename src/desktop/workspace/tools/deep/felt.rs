use super::{Position, Spot, amount, seat};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn show(ui: &Ui, b: Rect, spot: &Spot, p: Position<'_>) {
    panel(ui, b);
    let n = p.bets().len();
    let count = spot.line.len();
    let unit = if count == 1 { "move" } else { "moves" };
    let title = format!("{n} seats   ·   {count} {unit}");
    let top = b.shrink(19.).with_max_y(b.top() + 44.);
    heading(ui, top.left_center(), &title, 16., TEXT);
    right(
        ui,
        top.right_center(),
        "Preflop prices assume no later bets",
        14.,
        MUTED,
    );
    readout(ui, top, "no flop bets", || {
        format!("{title}. Preflop model. No bets after the flop is dealt.")
    });
    let a = b
        .shrink(16.)
        .with_min_y(b.top() + 58.)
        .with_max_y(b.bottom() - 20.);
    let c = a.center();
    let paint = ui.painter();
    let radius = a.size() * vec2(0.415, 0.389);
    paint.add(Shape::ellipse_filled(c, radius + vec2(10., 10.), WELL));
    paint.add(Shape::ellipse_filled(c, radius, rgb(20, 58, 58)));
    paint.add(Shape::ellipse_stroke(
        c,
        radius,
        Stroke::new(2., rgb(35, 91, 86)),
    ));
    paint.add(Shape::ellipse_stroke(
        c,
        radius * 0.88,
        Stroke::new(1., rgb(37, 79, 76)),
    ));
    let chips = spot.pot(p);
    let returned = p.pots().is_some_and(|v| v.uncalled.is_some());
    let caption = if returned { "PAID IN" } else { "POT" };
    let size = format!("{} bb", amount(chips));
    paint.text(
        c - vec2(0., 22.),
        Align2::CENTER_CENTER,
        caption,
        bold(13.),
        MINT,
    );
    paint.text(
        c + vec2(0., 8.),
        Align2::CENTER_CENTER,
        &size,
        bold(26.),
        TEXT,
    );
    readout(
        ui,
        Rect::from_center_size(c, vec2(156., 62.)),
        "deep pot",
        || {
            if returned {
                format!("Paid in {size} before returns.")
            } else {
                format!("Pot {size} including all payments.")
            }
        },
    );
    let locations: &[(f32, f32)] = match n {
        2 => &[(0.5, 0.14), (0.5, 0.86)],
        3 => &[(0.5, 0.14), (0.82, 0.78), (0.18, 0.78)],
        4 => &[(0.5, 0.13), (0.86, 0.5), (0.5, 0.87), (0.14, 0.5)],
        5 => &[
            (0.25, 0.13),
            (0.75, 0.13),
            (0.86, 0.57),
            (0.5, 0.87),
            (0.14, 0.57),
        ],
        6 => &[
            (0.27, 0.135),
            (0.73, 0.135),
            (0.86, 0.5),
            (0.73, 0.865),
            (0.27, 0.865),
            (0.14, 0.5),
        ],
        7 => &[
            (0.18, 0.13),
            (0.5, 0.10),
            (0.82, 0.13),
            (0.86, 0.5),
            (0.73, 0.865),
            (0.27, 0.865),
            (0.14, 0.5),
        ],
        8 => &[
            (0.18, 0.13),
            (0.5, 0.10),
            (0.82, 0.13),
            (0.86, 0.5),
            (0.82, 0.87),
            (0.5, 0.90),
            (0.18, 0.87),
            (0.14, 0.5),
        ],
        _ => &[
            (0.18, 0.12),
            (0.5, 0.10),
            (0.82, 0.12),
            (0.86, 0.38),
            (0.86, 0.63),
            (0.69, 0.885),
            (0.31, 0.885),
            (0.14, 0.63),
            (0.14, 0.38),
        ],
    };
    let w = (a.width() * 0.279).min(178.);
    for (i, &(u, v)) in locations.iter().enumerate() {
        let center = a.min + a.size() * vec2(u, v);
        let r = Rect::from_center_size(center, vec2(w, 81.));
        let here = p.actor() == Some(i);
        let out = p.live_mask() & (1 << i) == 0;
        let paid = p.bets()[i] + spot.game.ante;
        let stack = spot.game.stacks[i] - paid;
        let col = if here {
            MINT
        } else if out {
            MUTED
        } else {
            TEXT
        };
        let name = seat(n, i);
        let status = if out {
            "Folded".into()
        } else if stack == 0 {
            "All-in".into()
        } else {
            format!("{} bb left", amount(stack))
        };
        let put = format!("Paid {} bb", amount(paid));
        paint.rect_filled(r, 11, if here { rgb(21, 51, 55) } else { WELL });
        outline(ui, r, 11, if here { MINT } else { LINE });
        for (y, t, font, hue) in [
            (-22., name, bold(14.), col),
            (1., &status, FontId::proportional(14.), col),
            (
                22.,
                &put,
                FontId::proportional(13.),
                if out { MUTED } else { GOLD },
            ),
        ] {
            paint.text(center + vec2(0., y), Align2::CENTER_CENTER, t, font, hue);
        }
        let role = if here { "Next. " } else { "" };
        readout(ui, r, ("seat payments", i), || {
            format!("{name}. {role}{status}. {put}.")
        });
    }
}
