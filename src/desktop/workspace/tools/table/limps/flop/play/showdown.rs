//! Explain only cards visible to the learner. A fold wins without a runout.
use super::{FULL, Practice, SHORT, bb, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::features::describe;

pub(super) fn show(
    ui: &Ui,
    row: Rect,
    left: Rect,
    side: Rect,
    h: &Practice,
    selected: &mut usize,
) -> bool {
    let n = h.node();
    let pay = h.payments().unwrap();
    let total: u32 = n.committed().iter().sum();
    let shared = (0..6)
        .filter(|&s| pay[s] + i64::from(n.committed()[s]) > 0)
        .count()
        > 1;
    let contested = n.live_mask().count_ones() > 1;
    let title = if !contested {
        "Won by a fold"
    } else if shared {
        "Split pot"
    } else {
        "Showdown"
    };
    let caption = format!("{title}   ·   {} bb paid in", bb(total));
    heading(ui, row.left_center(), &caption, 19., TEXT);
    readout(
        ui,
        row.with_max_x(row.left() + 425.),
        "payout title",
        || caption.clone(),
    );
    if button(ui, row.with_min_x(row.right() - 146.), "Back to deal", None) || key(ui, Key::Escape)
    {
        return true;
    }
    panel(ui, left);
    let b = left.shrink(20.);
    let col = |x: f32, y| pos2(b.left() + x * b.width(), y);
    let y = b.top() + 16.;
    heading(ui, col(0., y), "Choose a seat", 16., TEXT);
    for (x, t) in [(0.566, "Paid"), (0.788, "Returned"), (1., "Net bb")] {
        right(ui, col(x, y), t, 14., MUTED);
    }
    let pitch = ((b.height() - 116.) / 6.).min(74.);
    let mut order = [0, 1, 2, 3, 4, 5];
    order.sort_by_key(|&s| {
        let in_pot = n.live_mask() & (1 << s) != 0;
        let strength = h
            .cards(s)
            .filter(|_| in_pot && contested)
            .map_or(0, |pair| describe(h.board(), pair).unwrap().strength);
        (!in_pot, std::cmp::Reverse(strength))
    });
    for (i, s) in order.into_iter().enumerate() {
        let y = b.top() + 42. + (i as f32 + 0.5) * pitch;
        let name = if h.hero() == s {
            format!("{} · You", SHORT[s])
        } else {
            FULL[s].into()
        };
        let tile = rect(b.left(), y - pitch / 2. + 3., b.width() * 0.39, pitch - 6.);
        if button(ui, tile, &name, (*selected == s).then_some(BLUE)) {
            *selected = s;
            ui.ctx().request_discard("Show another seat");
        }
        let paid = n.committed()[s];
        let returned = (i64::from(paid) + pay[s]) as u32;
        let net = format!("{:+.1}", pay[s] as f64 / 2.);
        right(ui, col(0.566, y), bb(paid), 15., MUTED);
        right(ui, col(0.788, y), bb(returned), 15., TEXT);
        right(
            ui,
            col(1., y),
            &net,
            15.,
            match pay[s] {
                1.. => MINT,
                ..=-1 => CORAL,
                _ => MUTED,
            },
        );
        readout(
            ui,
            tile.with_min_x(tile.right()).with_max_x(b.right()),
            ("payments", i),
            || {
                format!(
                    "{name}. Paid {}, returned {}, net {net} bb.",
                    bb(paid),
                    bb(returned)
                )
            },
        );
    }
    let note =
        "Returned includes your own chips. Subtract everything you paid to see your net result.";
    paragraph(ui, b.with_min_y(b.bottom() - 60.), note, MUTED);
    readout(ui, b.with_min_y(b.bottom() - 60.), "net formula", || {
        note.into()
    });
    detail(ui, side, h, *selected, shared);
    false
}

fn detail(ui: &Ui, r: Rect, h: &Practice, s: usize, shared: bool) {
    panel(ui, r);
    let b = r.shrink(22.);
    let pt = |y| b.min + vec2(0., y);
    let live = h.node().live_mask() & (1 << s) != 0;
    let win = h.payments().unwrap()[s] + i64::from(h.node().committed()[s]) > 0;
    let title = if !live {
        "Folded"
    } else if win && shared {
        "Split winner"
    } else if win {
        "Winner"
    } else {
        "Showed down"
    };
    let head = format!("{}   ·   {title}", FULL[s]);
    heading(ui, pt(16.), &head, 20., if win { MINT } else { TEXT });
    if !live || h.node().live_mask().count_ones() == 1 {
        let msg = if live {
            "Everyone else folded. The last player gets the pot, including any part of the bet nobody called. The hand ends here."
        } else {
            "A player who folds gives up the pot. The chips already paid stay in. Folded hands do not compete at showdown."
        };
        paragraph(ui, b.with_min_y(pt(68.).y), msg, MUTED);
        readout(ui, b, "uncontested", || format!("{head}. {msg}"));
        return;
    }
    let pair = h.cards(s).unwrap();
    let hand = describe(h.board(), pair).unwrap();
    for (i, c) in pair.into_iter().enumerate() {
        card(ui, rect(b.left() + 48. * i as f32, pt(50.).y, 43., 60.), c);
    }
    label(ui, pt(79.) + vec2(108., 0.), "Private cards", 15., MUTED);
    heading(ui, pt(150.), "Best five", 17., TEXT);
    let w = ((b.width() - 24.) / 5.).min(68.);
    for (i, c) in hand.best_five.iter().enumerate() {
        let tile = rect(b.left() + (w + 6.) * i as f32, pt(174.).y, w, w * 1.4);
        card(ui, tile, *c);
        let mine = pair.contains(c);
        ui.painter().text(
            tile.center_bottom() + vec2(0., 16.),
            Align2::CENTER_CENTER,
            if mine { "Hand" } else { "Board" },
            bold(13.),
            if mine { GOLD } else { MUTED },
        );
    }
    heading(ui, pt(320.), hand.label(), 18., TEXT);
    let source = match hand.hole_cards_used {
        0 => "The board makes this hand on its own.",
        1 => "One private card and four board cards make this hand.",
        _ => "Both private cards and three board cards make this hand.",
    };
    let reason = if win && shared {
        "The best hands tie. Suits never break a tie."
    } else if win {
        "These five beat the other hands."
    } else {
        "Another player made a better five."
    };
    let note = format!("{source} {reason}");
    paragraph(ui, b.with_min_y(pt(343.).y), &note, MUTED);
    readout(ui, b, "winning five", || {
        format!(
            "{head}. {}. Best five. {}. {}. {note}",
            card_names(&pair),
            card_names(&hand.best_five),
            hand.label()
        )
    });
}
