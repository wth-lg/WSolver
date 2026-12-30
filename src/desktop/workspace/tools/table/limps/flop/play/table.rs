use super::{Practice, SHORT, bb, verb};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn draw(ui: &Ui, r: Rect, h: &Practice, flop: [u8; 3]) {
    panel(ui, r);
    let pad = r.shrink(16.);
    let p = ui.painter();
    let n = h.node();
    let live = n.live_mask();
    let net = h.payments();
    let title = match (net, live.count_ones()) {
        (None, _) => ["On the flop", "On the turn", "On the river"][n.board_len() - 3],
        (Some(_), 1) => "Won by a fold",
        _ => "Showdown",
    };
    heading(ui, pad.min + vec2(0., 11.), title, 19., TEXT);
    let summary = format!(
        "{} in   ·   {} bb paid in",
        live.count_ones(),
        bb(n.committed().iter().sum())
    );
    right(ui, pad.right_top() + vec2(0., 11.), &summary, 15., MUTED);
    let arena = pad.with_min_y(pad.top() + 36.);
    let c = arena.center();
    let size = (arena.size() * 0.5).min(vec2(367., 264.));
    let radius = size - vec2(36., 19.);
    p.add(Shape::ellipse_filled(
        c,
        radius + vec2(9., 9.),
        rgb(41, 62, 78),
    ));
    p.add(Shape::ellipse_filled(c, radius, rgb(20, 68, 66)));
    p.add(Shape::ellipse_stroke(c, radius, Stroke::new(3., INK)));
    p.add(Shape::ellipse_stroke(
        c,
        radius - vec2(14., 14.),
        Stroke::new(1., rgb(41, 97, 93)),
    ));
    let board = [&flop[..], &h.board()[3..]].concat();
    let w = ((size.x - 132.) / 2.5 - 5.).clamp(34., 59.);
    let x = c.x - (board.len() as f32 * (w + 5.) - 5.) * 0.5;
    for (i, &v) in board.iter().enumerate() {
        card(
            ui,
            rect(x + (w + 5.) * i as f32, c.y - w * 0.92, w, w * 1.4),
            v,
        );
    }
    p.text(
        c + vec2(0., w * 0.48 + 24.),
        Align2::CENTER_CENTER,
        if net.is_some() {
            "Net by seat"
        } else {
            ["Flop", "Turn", "River"][n.board_len() - 3]
        },
        bold(15.),
        MINT,
    );
    let mut spoken = format!("{title}. {summary}. Board {}.", card_names(&board));
    for (i, (dx, dy)) in [
        (-1., 0.55),
        (-1., -0.55),
        (0., -1.),
        (1., -0.55),
        (1., 0.55),
        (0., 1.),
    ]
    .into_iter()
    .enumerate()
    {
        let hero = h.hero() == i;
        let visible = h.cards(i);
        let active = live & (1 << i) != 0;
        let pos = c + vec2((size.x - 57.) * dx, (size.y - 49.) * dy);
        let dark = rgb(21, 33, 46);
        let tag = if hero {
            format!("You · {}", SHORT[i])
        } else {
            SHORT[i].to_string()
        };
        let role = if hero {
            GOLD
        } else if active {
            TEXT
        } else {
            MUTED
        };
        let action = h.history().iter().rev().find(|(s, _)| *s == i);
        let latest = action.map_or_else(
            || if active { "In" } else { "Out" }.to_owned(),
            |&(_, a)| verb(a),
        );
        let value = if let Some(total) = net {
            format!("{:+.1} bb", total[i] as f64 / 2.)
        } else {
            format!("{} bb in", bb(n.committed()[i]))
        };
        let ink = match net.map(|a| a[i]) {
            Some(1..) => MINT,
            Some(..=-1) => CORAL,
            _ => MUTED,
        };
        let tile =
            Rect::from_center_size(pos, vec2(112., if visible.is_some() { 96. } else { 66. }));
        p.rect_filled(tile, 10, if active { dark } else { INK });
        if hero {
            p.rect_stroke(tile, 10, Stroke::new(1.5, GOLD), StrokeKind::Inside);
        }
        let at = |y| tile.center_top() + vec2(0., y);
        p.text(at(13.), Align2::CENTER_CENTER, &tag, bold(14.), role);
        p.text(
            at(33.),
            Align2::CENTER_CENTER,
            &latest,
            bold(13.),
            if active { TEXT } else { MUTED },
        );
        p.text(at(53.), Align2::CENTER_CENTER, &value, bold(13.), ink);
        spoken.push_str(&format!(" {tag}. {latest}. {value}."));
        if let Some(pair) = visible {
            for (j, v) in pair.into_iter().enumerate() {
                card(
                    ui,
                    rect(pos.x - 23. + j as f32 * 25., tile.top() + 63., 21., 30.),
                    v,
                );
            }
            spoken.push_str(&format!(" {}.", card_names(&pair)));
        }
    }
    readout(ui, pad, "practice showdown", || spoken.clone());
}
