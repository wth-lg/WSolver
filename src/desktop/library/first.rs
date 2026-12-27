//! The walkthrough lives only in the current egui context. Study owns the solve.
use super::*;
use chop_solver::cards::{Card, parse_card};

#[derive(Clone, Copy)]
enum Step {
    Hand,
    Price(Option<Answer>),
    Study,
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Quarter,
    Third,
    Half,
}

pub(in crate::desktop) fn show(ui: &Ui, start: bool, busy: bool) -> bool {
    let id = ui.make_persistent_id("first lesson");
    let mut step = if start {
        Step::Hand
    } else if let Some(saved) = ui.data(|d| d.get_temp::<Step>(id)) {
        saved
    } else {
        return false;
    };
    let modal = Modal::new(id)
        .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| lesson(ui, &mut step, busy));
    let close = modal.should_close();
    ui.data_mut(|d| {
        if close || modal.inner {
            d.remove::<Step>(id);
        } else {
            d.insert_temp(id, step);
        }
    });
    modal.inner && !close
}

fn lesson(ui: &mut Ui, step: &mut Step, busy: bool) -> bool {
    let (_, r) = ui.allocate_space(vec2(818., 512.));
    let p = r.min;
    heading(ui, p + vec2(0., 18.), CATCH.title, 24., TEXT);
    let n = match step {
        Step::Hand => 1,
        Step::Price(_) => 2,
        Step::Study => 3,
    };
    label(ui, p + vec2(268., 18.), format!("Step {n} of 3"), 14., TEXT);
    for i in 0..3 {
        let bar = rect(p.x + 355. + 63. * i as f32, p.y + 15., 56., 6.);
        ui.painter()
            .rect_filled(bar, 3, if i < n { MINT } else { LINE });
    }
    if button(ui, rect(r.right() - 88., p.y, 88., 36.), "Close", None) {
        ui.close();
    }

    table(ui, rect(p.x, p.y + 64., 336., 360.));
    let content = rect(p.x + 366., p.y + 64., 452., 360.);
    let y = r.bottom() - 43.;
    let next = rect(r.right() - 154., y, 154., 42.);
    let back = rect(p.x, y, 92., 42.);
    ui.painter()
        .hline(r.x_range(), y - 22., Stroke::new(1., LINE));
    match step {
        Step::Hand => {
            explain(
                ui,
                content,
                "Queens on the river",
                [
                    (
                        "The river",
                        "This is the last betting round. Both players share the five middle cards. A big blind (bb) is a forced bet at the start of a hand. We use it to count chips.",
                    ),
                    (
                        "Who acts first?",
                        "Your opponent is out of position (OOP) and acts first. You’re in position (IP), so you see their bet before you act.",
                    ),
                    (
                        "What can you beat?",
                        "Your queens lose to three kings but beat a pair of threes. With threes, your opponent is bluffing. They can bet kings more often than threes.",
                    ),
                ],
            );
            label(
                ui,
                back.left_center(),
                "Calling matches the bet. Folding gives up the pot.",
                15.,
                MUTED,
            );
            if button(ui, next, "Price the call", Some(MINT)) {
                *step = Step::Price(None);
            }
        }
        Step::Price(answer) => {
            question(ui, content, answer);
            if button(ui, back, "Back", None) {
                *step = Step::Hand;
            } else if *answer == Some(Answer::Third)
                && button(ui, next, "How to read Study", Some(MINT))
            {
                *step = Step::Study;
            }
        }
        Step::Study => {
            explain(
                ui,
                content,
                "What will the solver tell you?",
                [
                    (
                        "EV  ·  expected value",
                        "EV is what you earn on average. Folding earns 0 bb from here. At one bluff in three bets, calling also earns 0 bb. More bluffs favor calling. Fewer favor folding.",
                    ),
                    (
                        "Frequency  ·  how often to act",
                        "A mix means sometimes calling, sometimes folding with the same queens. Study’s Call 10 percentage tells you how often to call. One in three is your break-even win rate.",
                    ),
                    (
                        "Gap  ·  solve precision",
                        "The gap measures how much players could gain by changing strategy. The solver targets 0.03% of the starting pot. Tiny EV differences can change with more solving.",
                    ),
                ],
            );
            if button(ui, back, "Back", None) {
                *step = Step::Price(Some(Answer::Third));
            }
            if button(ui, back.translate(vec2(102., 0.)), "Replay", None) {
                *step = Step::Hand;
            }
            if busy {
                right(
                    ui,
                    next.right_center(),
                    "A solve is running. Wait for it to finish.",
                    15.,
                    MUTED,
                );
            } else {
                paragraph(
                    ui,
                    rect(p.x + 224., y + 3., 410., 42.),
                    "Solving replaces your current Study setup. Then try Fold or Call 10 in Practice to see your grade.",
                    TEXT,
                );
                return button(ui, next, "Solve in Study", Some(MINT));
            }
        }
    }
    false
}

fn explain(ui: &Ui, r: Rect, title: &str, sections: [(&str, &str); 3]) {
    heading(ui, r.min + vec2(0., 18.), title, 24., TEXT);
    for (i, (name, body)) in sections.into_iter().enumerate() {
        let y = r.top() + 67. + 101. * i as f32;
        heading(ui, pos2(r.left(), y), name, 16., MINT);
        paragraph(ui, rect(r.left(), y + 15., r.width(), 73.), body, TEXT);
    }
}

fn question(ui: &Ui, r: Rect, answer: &mut Option<Answer>) {
    let p = r.min;
    heading(
        ui,
        p + vec2(0., 18.),
        "Is a call worth the price?",
        24.,
        TEXT,
    );
    paragraph(
        ui,
        rect(p.x, p.y + 47., r.width(), 60.),
        "They bet 10 bb into a 10 bb pot. You risk 10 bb to win the 20 bb already there. That gives you pot odds of 2 to 1.",
        TEXT,
    );
    let third = (r.width() + 8.) / 3.;
    for (i, (name, cost)) in [
        ("Pot now", "20 bb"),
        ("Your call", "+ 10 bb"),
        ("Final pot", "= 30 bb"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = rect(p.x + third * i as f32, p.y + 100., third - 8., 63.);
        ui.painter().rect_filled(b, 8, WELL);
        label(ui, b.min + vec2(13., 17.), name, 13., MUTED);
        heading(ui, b.min + vec2(13., 42.), cost, 19., TEXT);
    }
    heading(
        ui,
        p + vec2(0., 195.),
        "How often must you win to break even?",
        18.,
        TEXT,
    );
    for (i, (choice, name)) in [
        (Answer::Quarter, "1 in 4"),
        (Answer::Third, "1 in 3"),
        (Answer::Half, "1 in 2"),
    ]
    .into_iter()
    .enumerate()
    {
        let b = rect(p.x + third * i as f32, p.y + 220., third - 8., 43.);
        if button(ui, b, name, (*answer == Some(choice)).then_some(MINT)) {
            *answer = Some(choice);
        }
    }
    let (title, text, color) = match answer {
        None => (
            "Choose a win rate",
            "At break-even you neither win nor lose chips on average.",
            MUTED,
        ),
        Some(Answer::Quarter) => (
            "1 in 4 is too low",
            "One win earns 20 bb. Three losses cost 30 bb. You’re down 10 bb over four calls. Try a higher share.",
            GOLD,
        ),
        Some(Answer::Half) => (
            "1 in 2 is too high",
            "One win earns 20 bb and one loss costs 10 bb. You’re already ahead by 10 bb over two calls. Try a lower share.",
            GOLD,
        ),
        Some(Answer::Third) => (
            "Exactly  ·  10 ÷ 30 = 1/3",
            "One win earns 20 bb. Two losses cost 20 bb. You break even when one in three bets is a bluff.",
            MINT,
        ),
    };
    heading(ui, p + vec2(0., 294.), title, 16., color);
    paragraph(ui, r.with_min_y(p.y + 311.), text, TEXT);
}

pub(in crate::desktop) fn cards() -> (&'static [Card], [Card; 2]) {
    static BOARD: std::sync::LazyLock<Vec<Card>> =
        std::sync::LazyLock::new(|| (CATCH.spot)().cards().expect("lesson board"));
    (
        &BOARD,
        ["Qd", "Qc"].map(|s| parse_card(s).expect("lesson card")),
    )
}

fn table(ui: &Ui, r: Rect) {
    let (board, queens) = cards();
    let p = ui.painter();
    p.rect_filled(r, 14, WELL);
    let x = r.center().x;
    let y = r.top();
    let center = |dy, text: &str, color| {
        p.text(
            pos2(x, y + dy),
            Align2::CENTER_CENTER,
            text,
            bold(15.),
            color,
        );
    };
    let cards = |cx: f32, top: f32, hand: &[Card]| {
        let start = cx - (hand.len() as f32 * 52. - 8.) / 2.;
        for (i, &c) in hand.iter().enumerate() {
            card(ui, rect(start + i as f32 * 52., y + top, 44., 60.), c);
        }
    };
    let pair = |a: &str, b: &str| [a, b].map(|s| parse_card(s).expect("lesson card"));
    center(22., "Opponent  ·  bets 10 bb", TEXT);
    cards(x - 77., 42., &pair("Kh", "Ks"));
    cards(x + 77., 42., &pair("3d", "3s"));
    center(73., "or", MUTED);
    for (offset, text) in [(-77., "Three kings"), (77., "Bluff")] {
        p.text(
            pos2(x + offset, y + 121.),
            Align2::CENTER_CENTER,
            text,
            bold(14.),
            GOLD,
        );
    }
    p.rect_filled(
        rect(r.left() + 11., y + 143., r.width() - 22., 105.),
        14,
        rgb(22, 69, 70),
    );
    center(161., "Pot  20 bb", TEXT);
    cards(x, 178., board);
    cards(x, 263., &queens);
    center(342., "You  ·  10 bb to call", MINT);
}
