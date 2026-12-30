use super::*;
use wsolver::three::physical::Game;

pub(super) fn paint(
    ui: &Ui,
    r: Rect,
    g: &Game<Adaptive>,
    node: Node<'_>,
    s: &Step,
    methods: bool,
) -> bool {
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 15.), "Explore hand", 21., TEXT);
    let h = (r.height() * 0.30).clamp(142., 175.);
    let felt = rect(x, y + 48., r.width(), h);
    ui.painter().rect_filled(felt, 13, rgb(19, 63, 61));
    outline(ui, felt, 13, rgb(46, 101, 94));
    let pots = node.pots();
    let pot = pots.as_ref().map_or_else(
        || {
            f64::from(g.tree().starting_pot())
                + node.committed().iter().map(|&v| f64::from(v)).sum::<f64>()
        },
        |v| v.total() as f64,
    );
    let now = format!("Pot   {} bb", pot / 100.);
    ui.painter().text(
        felt.center_top() + vec2(0., 26.),
        Align2::CENTER_CENTER,
        &now,
        bold(18.),
        TEXT,
    );
    let w = ((r.width() - 48.) / 5.).min((h - 62.) * 0.72);
    for (i, &v) in s.board.iter().enumerate() {
        let cx = felt.center().x + (i as f32 - (s.board.len() - 1) as f32 * 0.5) * (w + 6.);
        card(
            ui,
            Rect::from_center_size(pos2(cx, felt.center().y + 15.), vec2(w, w * 1.38)),
            v,
        );
    }
    readout(ui, felt, "current board", || {
        format!("{now}. Board {}", card_names(&s.board))
    });
    let line = rect(x, felt.bottom() + 10., r.width(), 38.);
    let compare = methods
        && button(
            ui,
            rect(line.right() - 137., line.top() - 3., 137., 34.),
            "Compare methods",
            None,
        );
    let line = if methods {
        line.with_max_x(line.right() - 147.)
    } else {
        line
    };
    crate::desktop::deal::fit(ui, line, &s.label, 15., BLUE);
    readout(ui, line, "previous", || s.label.clone());
    let pending = s.board.len() < node.board_len();
    let step = (r.bottom() - line.bottom() - 58.) / 3.;
    for i in 0..3 {
        let paid = node.committed()[i];
        let returned = pots
            .as_ref()
            .and_then(|p| p.uncalled)
            .filter(|&(s, _)| s == i)
            .map_or(0, |(_, extra)| extra);
        let left = g.stacks()[i] - paid + returned;
        let live = node.live_mask() & (1 << i) != 0;
        let actor = !pending && node.actor() == Some(i);
        let row = rect(x, line.bottom() + i as f32 * step, r.width(), step - 5.);
        let (status, color) = if !live {
            ("Folded", MUTED)
        } else if left == 0 {
            ("All-in", GOLD)
        } else if actor {
            ("To act", MINT)
        } else {
            ("", TEXT)
        };
        ui.painter()
            .rect_filled(row, 9, if actor { rgb(23, 59, 60) } else { WELL });
        let label_text = format!("Seat {}   {status}", i + 1);
        let stack = format!("{} bb", bb(left));
        let put = if returned == 0 {
            format!("{} bb in", bb(paid))
        } else {
            format!("{} bb in  ·  {} bb back", bb(paid), bb(returned))
        };
        let mid = row.center().y;
        heading(ui, pos2(x + 12., mid - 10.), &label_text, 15., color);
        right(ui, pos2(r.right() - 12., mid - 10.), &stack, 14., color);
        label(ui, pos2(x + 12., mid + 10.), &put, 13., MUTED);
        readout(ui, row, ("player", i), || {
            format!("{label_text}. {stack} left, {put}")
        });
    }
    compare
}

pub(super) fn all_in(g: &Game<Adaptive>, node: Node<'_>) -> bool {
    (0..3).any(|i| node.live_mask() & (1 << i) != 0 && node.committed()[i] == g.stacks()[i])
}

pub(super) fn outcome(ui: &Ui, r: Rect, game: &Game<Adaptive>, node: Node<'_>, out: &Outcome) {
    let title = if node.live_mask().count_ones() == 1 {
        "Won by a fold"
    } else if node.board_len() < 5 {
        if all_in(game, node) {
            "All-in result"
        } else {
            "Betting complete"
        }
    } else {
        "Showdown"
    };
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 20.), title, 25., TEXT);
    let note = if out.net.is_none() {
        "This line is never played. There is no conditional average to show."
    } else if node.board_len() < 5 && node.live_mask().count_ones() > 1 {
        "Net amounts include every legal runout after betting ends."
    } else {
        "Average net amounts across hands that reach this result."
    };
    paragraph(ui, rect(x, y + 59., r.width(), 60.), note, MUTED);
    readout(ui, r.with_max_y(y + 112.), "settlement", || {
        format!("{title}. {note}")
    });
    if let Some(net) = out.net {
        for (i, v) in net.into_iter().enumerate() {
            let row = rect(x, y + 111. + i as f32 * 63., r.width(), 55.);
            let name = format!("Seat {}", i + 1);
            let value = format!("{} bb", net_bb(v / 100.));
            ui.painter().rect_filled(row, 8, WELL);
            heading(ui, row.left_center() + vec2(15., 0.), &name, 16., TEXT);
            right(
                ui,
                row.right_center() - vec2(15., 0.),
                &value,
                17.,
                if v < 0. { CORAL } else { MINT },
            );
            readout(ui, row, ("payout", i), || format!("{name} net {value}"));
        }
    }

    let line_y = if out.net.is_some() {
        y + 319.
    } else {
        y + 127.
    };
    pot_rows(
        ui,
        r.with_min_y(line_y),
        &node.pots().expect("the hand is complete"),
    );
}

pub(super) fn pot_rows(ui: &Ui, r: Rect, pots: &wsolver::table::Pots) {
    let x = r.left();
    let mut top = r.top();
    let row = |top: &mut f32, title: &str, ticks: u64, detail: String, tint: Color32| {
        let line = rect(x, *top, r.width(), 39.);
        let p = line.center().y;
        let bb = format!("{} bb", ticks as f64 / 100.);
        heading(ui, pos2(x + 8., p), title, 15., tint);
        heading(ui, pos2(x + 122., p), &bb, 16., TEXT);
        right(ui, pos2(r.right() - 8., p), &detail, 15., MUTED);
        readout(ui, line, ("pot", title), || {
            format!("{title} {bb}. {detail}")
        });
        *top += 41.;
    };
    ui.painter()
        .hline(r.x_range(), r.top() - 6., Stroke::new(1., LINE));
    for (i, p) in pots.layers().iter().enumerate() {
        let seats = (0..3)
            .filter(|&s| p.eligible & (1 << s) != 0)
            .map(|s| (s + 1).to_string())
            .collect::<Vec<_>>();
        let detail = if seats.len() == 1 {
            format!("Seat {} only", seats[0])
        } else {
            format!("Seats {} can win", seats.join(", "))
        };
        row(
            &mut top,
            if i == 0 { "Main pot" } else { "Side pot" },
            p.amount,
            detail,
            BLUE,
        );
    }
    if let Some((seat, amount)) = pots.uncalled {
        row(
            &mut top,
            "Uncalled",
            u64::from(amount),
            format!("Returned to Seat {}", seat + 1),
            GOLD,
        );
    }
}
