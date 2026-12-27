use super::*;

pub(super) fn show(
    ui: &Ui,
    area: Rect,
    gap: f32,
    pair: [usize; 2],
    q: &AllIn,
    outcome: &mut Outcome,
) {
    let top = area.with_max_y(area.top() + (area.height() * 0.39).min(260.));
    let bottom = area.with_min_y(top.bottom() + gap);
    panel(ui, top);
    panel(ui, bottom);
    comparison(ui, top.shrink(15.), pair, q);
    ledger(ui, bottom.shrink(14.), pair, q, outcome);
}

fn comparison(ui: &Ui, r: Rect, [hero, rival]: [usize; 2], q: &AllIn) {
    let (a, b) = (hero + 1, rival + 1);
    let x = r.left();
    let y = r.top();
    let cover = match q.before[hero].stack.total_cmp(&q.before[rival].stack) {
        std::cmp::Ordering::Greater => format!("Seat {a} covers Seat {b}"),
        std::cmp::Ordering::Less => format!("Seat {b} covers Seat {a}"),
        std::cmp::Ordering::Equal => format!("Seats {a} and {b} have equal stacks"),
    };
    heading(ui, pos2(x, y + 13.), cover, 21., TEXT);
    label(
        ui,
        pos2(x, y + 42.),
        format!(
            "Each risks {} chips  ·  No posts or ties",
            number(q.effective_stack, 5)
        ),
        15.,
        MUTED,
    );
    let (price, caption, color) = match q.break_even {
        BreakEven::Probability(p) => (
            if p > 0. && p < 0.000001 {
                "<0.0001%".into()
            } else if p < 1. && p > 0.999999 {
                ">99.9999%".into()
            } else {
                format!("{:.4}%", p * 100.)
            },
            if p == 0. {
                "A loss leaves your value unchanged"
            } else {
                "Win rate to break even"
            },
            GOLD,
        ),
        BreakEven::Indifferent => (
            "Any win rate".into(),
            "Both outcomes keep your value",
            MUTED,
        ),
        BreakEven::Unresolved => (
            "Unavailable".into(),
            "Precision limit · No reliable rate",
            CORAL,
        ),
    };
    right(ui, pos2(r.right(), y + 9.), caption, 14., MUTED);
    ui.painter().text(
        pos2(r.right(), y + 40.),
        Align2::RIGHT_CENTER,
        price,
        bold(25.),
        color,
    );
    let step = (r.height() - 67.) / 4.;
    let row_y = |i: f32| y + 67. + step * (i + 0.5);
    let col = |i: usize| x + r.width() * (0.37 + 0.21 * i as f32);
    heading(
        ui,
        pos2(x + 8., row_y(0.)),
        format!("You · Seat {a}"),
        14.,
        MINT,
    );
    for (i, name) in ["Regular", "Cash now", "Future", "Total"]
        .into_iter()
        .enumerate()
    {
        right(ui, pos2(col(i) - 8., row_y(0.)), name, 14., MUTED);
    }
    for (i, (name, seats, ink)) in [
        ("Before", &q.before, TEXT),
        ("You win", &q.after_win, MINT),
        ("You lose", &q.after_loss, CORAL),
    ]
    .into_iter()
    .enumerate()
    {
        let cy = row_y(i as f32 + 1.);
        let s = &seats[hero];
        if i == 0 {
            ui.painter()
                .rect_filled(rect(x, cy - step * 0.5, r.width(), step), 7, WELL);
        }
        heading(ui, pos2(x + 8., cy), name, 15., ink);
        for (j, v) in [s.regular, s.cash, s.future, s.total()]
            .into_iter()
            .enumerate()
        {
            let text = number(v, 6);
            let size = if text.len() > 11 { 14. } else { 16. };
            ui.painter().text(
                pos2(col(j) - 8., cy),
                Align2::RIGHT_CENTER,
                text,
                if j == 3 {
                    bold(size)
                } else {
                    FontId::proportional(size)
                },
                if j == 3 { ink } else { TEXT },
            );
        }
    }
}

fn ledger(ui: &Ui, r: Rect, [hero, rival]: [usize; 2], q: &AllIn, outcome: &mut Outcome) {
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 16.), "All seats", 19., TEXT);
    let w = (r.width() / 5.).min(155.);
    for (i, (view, name)) in [
        (Outcome::Before, "Before".into()),
        (Outcome::Win, format!("Seat {} wins", hero + 1)),
        (Outcome::Loss, format!("Seat {} wins", rival + 1)),
    ]
    .into_iter()
    .enumerate()
    {
        let bounds = rect(r.right() - (3 - i) as f32 * w + 5., y, w - 5., 32.);
        if option(ui, bounds, &name, "All seats", view == *outcome) && *outcome != view {
            *outcome = view;
            ui.ctx().request_discard("Inspect settlement");
        }
    }
    let (seats, note) = match outcome {
        Outcome::Before => (
            &q.before,
            "Claimable is the cash part of a bounty. Total includes regular prizes, cash and future receipts.".into(),
        ),
        Outcome::Win => (&q.after_win, settlement(&q.before, &q.after_win, hero, rival)),
        Outcome::Loss => (&q.after_loss, settlement(&q.before, &q.after_loss, rival, hero)),
    };
    label(ui, pos2(x, y + 52.), note, 14., TEXT);
    let col = |i: usize| x + 48. + (r.width() - 53.) * (i + 1) as f32 / 7.;
    label(ui, pos2(x + 5., y + 80.), "Seat", 13., MUTED);
    for (i, title) in [
        "Chips",
        "Regular",
        "Cash now",
        "Future",
        "Total",
        "Bounty",
        "Claimable",
    ]
    .into_iter()
    .enumerate()
    {
        right(ui, pos2(col(i), y + 80.), title, 13., MUTED);
    }
    let step = ((r.height() - 94.) / seats.len() as f32).min(47.);
    for (i, s) in seats.iter().enumerate() {
        let row = rect(x, y + 94. + i as f32 * step, r.width(), step - 1.);
        let cy = row.center().y;
        let color = if i == hero {
            MINT
        } else if i == rival {
            GOLD
        } else {
            TEXT
        };
        if i == hero || i % 2 == 0 {
            ui.painter()
                .rect_filled(row, 5, if i == hero { rgb(24, 57, 61) } else { WELL });
        }
        heading(ui, pos2(x + 7., cy), i + 1, 14., color);
        for (j, v) in [
            s.stack,
            s.regular,
            s.cash,
            s.future,
            s.total(),
            s.head,
            s.claimable,
        ]
        .into_iter()
        .enumerate()
        {
            let text = if j == 0 && v == 0. {
                "Out".into()
            } else {
                number(v, 3)
            };
            let ink = if j == 4 {
                color
            } else if j >= 5 {
                MUTED
            } else {
                TEXT
            };
            right(
                ui,
                pos2(col(j), cy),
                &text,
                if text.len() > 9 { 13. } else { 14. },
                ink,
            );
        }
    }
}

fn settlement(before: &[Seat], rows: &[Seat], winner: usize, loser: usize) -> String {
    if rows[loser].stack > 0. {
        return "Both players still have chips. No bounty pays out.".into();
    }
    let payout = number(rows[loser].regular, 3);
    if rows[winner].cash == 0. {
        return format!(
            "Seat {} out · {payout} guaranteed. No bounty cash is due.",
            loser + 1
        );
    }
    let cash = number(rows[winner].cash, 3);
    let seat = winner + 1;
    let event = if rows.len() == 2 {
        format!("Seat {seat} collects both bounties ({cash}).")
    } else if before[loser].head > before[loser].claimable {
        format!("Seat {seat} gets {cash} cash + {cash} on their bounty.")
    } else {
        format!("Seat {seat} collects {cash} in cash.")
    };
    format!("Seat {} out · {payout} guaranteed. {event}", loser + 1)
}
