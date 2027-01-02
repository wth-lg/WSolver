use super::super::super::result::price;
use super::*;

pub(super) enum Pick {
    Hand(usize),
    Retry,
    New,
}

pub(super) fn show(
    ui: &Ui,
    area: Rect,
    view: &View<'_>,
    answers: &[Option<usize>; 5],
    node: Node<'_>,
) -> Option<Pick> {
    let questions = view.questions;
    let actions = view.actions;
    let board = view.board.cards();
    panel(ui, area);
    let b = area.shrink(23.);
    let lower = b.with_min_y(b.bottom() - 45.);
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    let x = |f| b.left() + b.width() * f;
    let mixed = view.flops.is_some();
    let full = view.board.exact_river();
    let [hand, choice, result_col, one, two] = if mixed {
        [0.217, 0.295, 0.489, 0.617, 0.789]
    } else {
        [0.106, 0.205, 0.44, 0.595, 0.765]
    };
    if mixed {
        label(ui, pos2(x(0.046), b.top() + 73.), "Flop", 14., MUTED);
        label(ui, pos2(x(hand) - 26., b.top() + 73.), "Hand", 14., MUTED);
    } else {
        label(ui, pos2(x(0.016), b.top() + 73.), "Hand", 14., MUTED);
    }
    let cols = [
        (choice, "Your choice"),
        (result_col, "Result"),
        (
            one,
            if full {
                "Your move minus best alternative"
            } else {
                "Set 1"
            },
        ),
    ];
    if !full {
        label(ui, pos2(x(two), b.top() + 73.), "Set 2", 14., MUTED);
    }
    for (f, name) in cols {
        label(ui, pos2(x(f), b.top() + 73.), name, 14., MUTED);
    }
    let h = ((b.height() - 162.) / 5.).min(85.);
    let mut ahead = 0;
    let mut behind = 0;
    for i in 0..5 {
        let q = &questions[i];
        let m = answers[i].unwrap();
        let a = prices::name(node, actions[m]);
        let result = q.assess(m);
        let signal = answer::signal(&result, full);
        ahead += usize::from(signal == Signal::Ahead);
        behind += usize::from(signal == Signal::Behind);
        let (grade, tone) = answer::title(signal);
        let cards = combo_cards(q.hand);
        let r = rect(b.left(), b.top() + 96. + h * i as f32, b.width(), h - 5.);
        let hit = hit(ui, r, ("review board hand", i));
        let mut label_text = format!("Review hand {}. {}", i + 1, card_names(&cards));
        if let Some(flops) = view.flops {
            label_text.push_str(&format!(". Flop {}", card_names(&flops[i])));
        }
        hit.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label_text));
        ui.painter().rect_filled(r, 9, WELL);
        if hit.has_focus() || hit.hovered() {
            outline(ui, r, 9, MINT);
        }
        let at = |f| pos2(x(f), r.center().y);
        heading(ui, at(0.016), (i + 1).to_string(), 15., MUTED);
        if let Some(flops) = view.flops {
            for (j, &c) in flops[i].iter().enumerate() {
                let pos = at(0.046) + vec2(j as f32 * 39., -12.);
                card_badge(ui, Rect::from_min_size(pos, vec2(35., 24.)), c);
            }
        }
        combo(ui, Rect::from_center_size(at(hand), vec2(69., 26.)), cards);
        heading(ui, at(choice), &a, 15., TEXT);
        heading(ui, at(result_col), grade, 15., tone);
        let values = result.map_or_else(
            |_| ["—".into(), "—".into()],
            |item| item.gaps.map(|v| format!("{} bb", price(v.ticks / 2.))),
        );
        label(ui, at(one), &values[0], 15., TEXT);
        if !full {
            label(ui, at(two), &values[1], 15., TEXT);
        }
        right(ui, r.right_center() - vec2(14., 0.), "›", 21., MINT);
        readout(ui, r, ("board review", i), || {
            if full {
                format!(
                    "{label_text}. {a}. {grade}. Your move minus best alternative {}.",
                    values[0]
                )
            } else {
                format!(
                    "{label_text}. {a}. {grade}. Set 1 {}. Set 2 {}.",
                    values[0], values[1]
                )
            }
        });
        if hit.clicked() || key(ui, keys[i]) {
            return Some(Pick::Hand(i));
        }
    }
    let result = format!(
        "{ahead} ahead    ·    {behind} behind    ·    {} ungraded",
        5 - ahead - behind
    );
    heading(ui, b.min + vec2(0., 16.), &result, 20., TEXT);
    let detail = if view.flops.is_some() {
        right(
            ui,
            b.right_top() + vec2(0., 16.),
            "Five different flops",
            16.,
            MINT,
        );
        "Five different flops".to_string()
    } else {
        for (i, &card_id) in board.iter().enumerate() {
            card_badge(
                ui,
                rect(b.right() - 245. + i as f32 * 50., b.top() + 2., 45., 28.),
                card_id,
            );
        }
        format!("Board {}", card_names(board))
    };
    let note = if full {
        "Close means within 0.01 bb. Select a hand to review it."
    } else {
        "Choose a row to review the two moves and their difference."
    };
    label(ui, lower.left_center(), note, 14., MUTED);
    readout(ui, b.with_max_y(b.top() + 87.), "exercise results", || {
        format!("{result}. {detail}. {note}")
    });
    let try_again = rect(lower.right() - 405., lower.top(), 201., 45.);
    if button(ui, try_again, "Retry these hands", None) || key(ui, Key::R) {
        return Some(Pick::Retry);
    }
    if button(
        ui,
        lower.with_min_x(lower.right() - 192.),
        if view.flops.is_some() {
            "Five new flops"
        } else {
            "Five new hands"
        },
        Some(MINT),
    ) || key(ui, Key::N)
    {
        return Some(Pick::New);
    }
    None
}
