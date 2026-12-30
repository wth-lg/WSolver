use super::{Action, Node, SHORT, bb};
use crate::desktop::paint::*;
use eframe::egui::*;

fn chip(p: &Painter, c: Pos2, ink: Color32) {
    p.circle_filled(c + vec2(0., 2.), 8., INK);
    p.circle_filled(c, 8., ink);
    p.circle_stroke(c, 5., Stroke::new(1., INK));
    for j in 0..6 {
        let r = Vec2::angled(j as f32 * std::f32::consts::TAU / 6.);
        p.line_segment([c + r * 5.8, c + r * 8.], Stroke::new(2., INK));
    }
}

pub(super) fn draw(ui: &Ui, r: Rect, n: Node<'_>, line: &[(usize, Action)], three_bets: bool) {
    panel(ui, r);
    let p = ui.painter();
    let pad = r.shrink(18.);
    let active = n.live_mask().count_ones();
    heading(ui, pad.min + vec2(0., 12.), "At the table", 18., TEXT);
    right(
        ui,
        pad.right_top() + vec2(0., 12.),
        format!("{active} in  ·  100 bb each"),
        14.,
        MUTED,
    );

    let arena = pad
        .with_min_y(pad.top() + 36.)
        .with_max_y(pad.bottom() - 52.);
    let c = arena.center();
    let radius = vec2(
        (arena.width() * 0.39).min(320.),
        (arena.height() * 0.413).min(223.),
    );
    p.add(Shape::ellipse_filled(
        c + vec2(0., 6.),
        radius + vec2(9., 9.),
        rgb(9, 15, 24),
    ));
    p.add(Shape::ellipse_filled(
        c,
        radius + vec2(8., 8.),
        rgb(44, 60, 76),
    ));
    p.add(Shape::ellipse_filled(c, radius, rgb(22, 66, 68)));
    p.add(Shape::ellipse_stroke(c, radius, Stroke::new(3., INK)));
    p.add(Shape::ellipse_stroke(
        c,
        radius - vec2(16., 16.),
        Stroke::new(1., rgb(41, 91, 91)),
    ));
    let pot = format!("{} bb", bb(n.bets().iter().sum()));
    p.text(
        c - vec2(0., 18.),
        Align2::CENTER_CENTER,
        "POT",
        bold(12.),
        MINT,
    );
    p.text(
        c + vec2(0., 9.),
        Align2::CENTER_CENTER,
        &pot,
        bold(29.),
        TEXT,
    );
    let players = if active == 1 {
        "1 player in".to_owned()
    } else {
        format!("{active} players in")
    };
    let mut spoken = format!("Pot {pot}. {players}.");
    let w = (arena.width() * 0.244).clamp(110., 145.);
    let x = (arena.width() * 0.5 - w * 0.5).min(radius.x * 0.99);
    let y = (arena.height() * 0.5 - 29.).min(radius.y * 1.07);
    for (i, (dx, dy)) in [
        (-1., 0.57),
        (-1., -0.57),
        (0., -1.),
        (1., -0.57),
        (1., 0.57),
        (0., 1.),
    ]
    .into_iter()
    .enumerate()
    {
        let d = vec2(x * dx, y * dy);
        let seat = Rect::from_center_size(c + d, vec2(w, 58.));
        let paid = n.bets()[i];
        let live = n.live_mask() & (1 << i) != 0;
        let now = n.actor() == Some(i);
        let last = line.iter().rev().find(|(a, _)| *a == i).map(|(_, a)| *a);
        let action = match last {
            Some(Action::Fold) => "Folded",
            Some(Action::Check) => "Checked",
            Some(Action::RaiseTo(_)) => "Raised",
            Some(Action::Call) => "Called",
            None if paid > 0 => "Posted",
            None => "Waiting",
        };
        let amount = if paid == 0 {
            action.into()
        } else {
            format!("{action} · {} in", bb(paid))
        };
        let status = if now { " to act" } else { "" };
        let title = format!("{}{status}", SHORT[i]);
        spoken.push_str(&format!(" {title}. {action}. {} bb in.", bb(paid)));
        let fill = if now {
            MINT
        } else if live {
            rgb(31, 44, 60)
        } else {
            WELL
        };
        p.rect_filled(seat.translate(vec2(0., 3.)), 11, INK);
        p.rect_filled(seat, 11, fill);
        outline(
            ui,
            seat,
            11,
            if now {
                MINT
            } else if live {
                rgb(69, 88, 106)
            } else {
                LINE
            },
        );
        p.text(
            seat.center() - vec2(0., 10.),
            Align2::CENTER_CENTER,
            title,
            bold(14.),
            if now {
                INK
            } else if live {
                TEXT
            } else {
                MUTED
            },
        );
        p.text(
            seat.center() + vec2(0., 10.),
            Align2::CENTER_CENTER,
            amount,
            FontId::proportional(13.),
            if now { INK } else { MUTED },
        );
        if i == 3 {
            let puck = seat.left_top() + vec2(1., 3.);
            p.circle_filled(puck, 10., TEXT);
            p.text(puck, Align2::CENTER_CENTER, "D", bold(12.), INK);
        }
        if paid > 0 {
            let place = c + d * 0.49;
            let color = if paid > 2 { GOLD } else { BLUE };
            for k in 0..paid.min(4) {
                chip(p, place - vec2(0., k as f32 * 3.), color);
            }
        }
    }
    readout(ui, arena, "six-seat table", || spoken.clone());
    let raised = line
        .iter()
        .rposition(|(_, a)| matches!(a, Action::RaiseTo(_)));
    let note = match n.actor() {
        None if active == 1 => "Everyone else folded. There is no need to show cards.",
        None => "The board runs out without another bet. Best hand wins or ties.",
        Some(_) if three_bets && raised.is_none() => {
            "The first player in must raise. A 3-bet is the next raise, counting the big blind as the first bet."
        }
        Some(_) if three_bets && n.choices().any(|(a, _)| matches!(a, Action::RaiseTo(_))) => {
            if line[raised.unwrap() + 1..]
                .iter()
                .any(|(_, a)| *a == Action::Call)
            {
                "A squeeze is a 3-bet after a raise and at least one call. The earlier players get another turn."
            } else {
                "A 3-bet raises the opening bet. The first raiser will get another turn."
            }
        }
        Some(_) if three_bets => {
            "The 3-bet closes the raising here. Each remaining player can call or fold."
        }
        Some(_) if raised.is_some() => {
            "Once someone raises here, the other players can only call or fold."
        }
        _ => {
            "A limp is a call of the big blind before anyone raises. Amounts are in big blinds (bb)."
        }
    };
    paragraph(ui, pad.with_min_y(pad.bottom() - 34.), note, MUTED);
    readout(ui, pad.with_min_y(pad.bottom() - 34.), "table note", || {
        note.into()
    });
}
