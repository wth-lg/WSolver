//! The walkthrough lives only in the current egui context. Study owns the solve.
mod price;
use super::*;
use chop_solver::cards::{Card, parse_card};
use price::Choice;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Hand,
    Price(Option<Answer>),
    Play(Option<Choice>),
    Study(Option<Choice>),
    Confirm(Option<Choice>),
}

#[derive(Clone, Copy, PartialEq)]
enum Answer {
    Quarter,
    Third,
    Half,
}

pub(in crate::desktop) fn show(ui: &Ui, start: bool, busy: bool) -> bool {
    walkthrough(ui, start, busy, false)
}

pub(in crate::desktop) fn home(ui: &Ui, start: bool, busy: bool) -> bool {
    walkthrough(
        ui,
        start && !ui.input(|i| i.events.iter().any(held)),
        busy,
        true,
    )
}

fn held(event: &Event) -> bool {
    matches!(
        event,
        Event::Key {
            key: Key::Space | Key::Enter,
            repeat: true,
            pressed: true,
            ..
        }
    )
}

fn walkthrough(ui: &Ui, start: bool, busy: bool, home: bool) -> bool {
    let opener = if home { "Start lesson" } else { "Start here" };
    let id = ui.make_persistent_id(("first lesson", opener));
    let restore = id.with("restore");
    let mut step = if start {
        Step::Hand
    } else if let Some(saved) = ui.data(|d| d.get_temp::<Step>(id)) {
        saved
    } else {
        // The opener still sits behind the modal on the closing pass.
        if ui.data_mut(|d| d.remove_temp::<()>(restore)).is_some() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(opener)));
        }
        return false;
    };
    // A held key must not activate the next step's newly focused control.
    if home {
        ui.input_mut(|input| input.events.retain(|event| !held(event)));
    }
    let previous = step;
    let modal = Modal::new(id)
        .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| {
            let solve = lesson(ui, &mut step, busy, home);
            if start || step != previous {
                if home || !ui.input(|i| i.pointer.any_click()) {
                    let target = match step {
                        Step::Hand => "Price the call",
                        Step::Price(None | Some(Answer::Quarter)) => "1 in 4",
                        Step::Price(Some(Answer::Half)) => "1 in 2",
                        Step::Price(Some(Answer::Third)) if home => "Try a new bet",
                        Step::Price(Some(Answer::Third)) => "How to read Study",
                        Step::Play(None) => "Fold",
                        Step::Play(Some(_)) => "Finish lesson",
                        Step::Study(_) | Step::Confirm(_) if busy => "Back",
                        Step::Study(_) => "Solve in Study",
                        Step::Confirm(_) => "Cancel",
                    };
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
                }
                ui.ctx().request_discard("Show lesson step");
            }
            solve
        });
    let close = modal.should_close();
    // The dialog is a separate area. Keep covered workspace controls out of its reading order.
    ui.ctx()
        .accesskit_node_builder(ui.unique_id(), |node| node.set_hidden());
    if close {
        if home || !ui.input(|i| i.pointer.any_click()) {
            ui.data_mut(|d| d.insert_temp(restore, ()));
        }
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| {
        if close || modal.inner {
            d.remove::<Step>(id);
        } else {
            d.insert_temp(id, step);
        }
    });
    modal.inner && !close
}

fn lesson(ui: &mut Ui, step: &mut Step, busy: bool, home: bool) -> bool {
    let (_, r) = ui.allocate_space(vec2(818., 512.));
    let p = r.min;
    heading(ui, p + vec2(0., 18.), CATCH.title, 24., TEXT);
    let n = match step {
        Step::Hand => 1,
        Step::Price(_) => 2,
        _ => 3,
    };
    let step_label = if home && matches!(step, Step::Study(_) | Step::Confirm(_)) {
        "Optional".into()
    } else {
        format!("Step {n} of 3")
    };
    label(ui, p + vec2(268., 18.), &step_label, 14., TEXT);
    ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
        node.set_modal();
        node.set_label(format!("{}. {step_label}", CATCH.title));
    });
    for i in 0..3 {
        let bar = rect(p.x + 355. + 63. * i as f32, p.y + 15., 56., 6.);
        ui.painter()
            .rect_filled(bar, 3, if i < n { MINT } else { LINE });
    }
    if button(ui, rect(r.right() - 88., p.y, 88., 36.), "Close", None) {
        ui.close();
    }

    let bet = if matches!(step, Step::Play(_)) {
        price::BET
    } else {
        10
    };
    table(ui, rect(p.x, p.y + 64., 336., 360.), bet);
    let content = rect(p.x + 366., p.y + 64., 452., 360.);
    let y = r.bottom() - 43.;
    let next = rect(r.right() - 154., y, 154., 42.);
    let back = rect(p.x, y, 92., 42.);
    ui.painter()
        .hline(r.x_range(), y - 22., Stroke::new(1., LINE));
    match *step {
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
            let hint = "Calling matches the bet. Folding gives up the pot.";
            label(ui, back.left_center(), hint, 15., MUTED);
            readout(ui, back.with_max_x(next.left()), "call hint", || {
                hint.into()
            });
            if button(ui, next, "Price the call", Some(MINT)) {
                *step = Step::Price(None);
            }
        }
        Step::Price(ref mut answer) => {
            question(ui, content, answer);
            if button(ui, back, "Back", None) {
                *step = Step::Hand;
            } else if *answer == Some(Answer::Third) {
                let study = if home {
                    next.translate(vec2(-168., 0.))
                } else {
                    next
                };
                if button(ui, study, "How to read Study", (!home).then_some(MINT)) {
                    *step = Step::Study(None);
                } else if home && button(ui, next, "Try a new bet", Some(MINT)) {
                    *step = Step::Play(None);
                }
            }
        }
        Step::Play(answer) => price::play(ui, content, back, next, step, answer),
        Step::Study(from) | Step::Confirm(from) => {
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
            if matches!(step, Step::Confirm(_)) && !busy {
                let warning = "Replace Study with the original 10 bb bet? Unsaved edits will be lost and any live run will end.";
                let note = rect(p.x, y + 2., 476., 42.);
                paragraph(ui, note, warning, TEXT);
                readout(ui, note, "confirm solve", || warning.into());
                // A second click on Solve in Study must never confirm replacement.
                let replace = button(
                    ui,
                    next.translate(vec2(-168., 0.)),
                    "Replace Study",
                    Some(GOLD),
                );
                if button(ui, next, "Cancel", None) {
                    *step = Step::Study(from);
                    return false;
                }
                return replace;
            }
            if button(ui, back, "Back", None) {
                *step = match from {
                    Some(choice) => Step::Play(Some(choice)),
                    None => Step::Price(Some(Answer::Third)),
                };
            }
            if button(ui, back.translate(vec2(102., 0.)), "Replay", None) {
                *step = Step::Hand;
            }
            if busy {
                let wait = "A solve is running. Wait for it to finish.";
                right(ui, next.right_center(), wait, 15., MUTED);
                readout(ui, next.with_min_x(p.x + 224.), "busy", || wait.into());
            } else {
                let warning = if home {
                    "Study solves the original 10 bb bet. The solver chooses how often to bluff. Our fixed example ends here."
                } else {
                    "Solving replaces your current Study setup. Then try Fold or Call 10 in Practice to see your grade."
                };
                let note = rect(p.x + 224., y + 3., 410., 42.);
                paragraph(ui, note, warning, TEXT);
                readout(ui, note, "solve warning", || warning.into());
                if button(ui, next, "Solve in Study", Some(MINT)) {
                    if !home {
                        return true;
                    }
                    *step = Step::Confirm(from);
                }
            }
        }
    }
    false
}

fn explain(ui: &Ui, r: Rect, title: &str, sections: [(&str, &str); 3]) {
    heading(ui, r.min + vec2(0., 18.), title, 24., TEXT);
    readout(ui, r.with_max_y(r.top() + 36.), "lesson title", || {
        title.into()
    });
    for (i, (name, body)) in sections.into_iter().enumerate() {
        let y = r.top() + 67. + 101. * i as f32;
        heading(ui, pos2(r.left(), y), name, 16., MINT);
        paragraph(ui, rect(r.left(), y + 15., r.width(), 73.), body, TEXT);
        readout(ui, rect(r.left(), y - 12., r.width(), 100.), name, || {
            format!("{name}\n{body}")
        });
    }
}

fn ledger(ui: &Ui, r: Rect, bet: i32) {
    let p = r.min;
    let third = (r.width() + 8.) / 3.;
    for (i, (name, cost)) in [
        ("Pot now", format!("{} bb", 10 + bet)),
        ("Your call", format!("+ {bet} bb")),
        ("Final pot", format!("= {} bb", 10 + 2 * bet)),
    ]
    .into_iter()
    .enumerate()
    {
        let b = rect(p.x + third * i as f32, p.y + 100., third - 8., 63.);
        ui.painter().rect_filled(b, 8, WELL);
        label(ui, b.min + vec2(13., 17.), name, 13., MUTED);
        heading(ui, b.min + vec2(13., 42.), &cost, 19., TEXT);
        readout(ui, b, name, || format!("{name} {cost}"));
    }
}

fn question(ui: &Ui, r: Rect, answer: &mut Option<Answer>) {
    let p = r.min;
    let title = "Is a call worth the price?";
    let price = "They bet 10 bb into a 10 bb pot. You risk 10 bb to win the 20 bb already there. That gives you pot odds of 2 to 1.";
    heading(ui, p + vec2(0., 18.), title, 24., TEXT);
    paragraph(ui, rect(p.x, p.y + 47., r.width(), 60.), price, TEXT);
    readout(ui, r.with_max_y(p.y + 100.), "price", || {
        format!("{title} {price}")
    });
    ledger(ui, r, 10);
    let third = (r.width() + 8.) / 3.;
    let prompt = "How often must you win to break even?";
    heading(ui, p + vec2(0., 195.), prompt, 18., TEXT);
    readout(
        ui,
        rect(p.x, p.y + 177., r.width(), 36.),
        "question",
        || prompt.into(),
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
        let selected = *answer == Some(choice);
        let option = button_response(ui, b, name, selected.then_some(MINT));
        option.widget_info(|| {
            WidgetInfo::selected(Role::RadioButton, option.enabled(), selected, name)
        });
        if option.clicked() {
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
    let feedback = ui.interact(
        r.with_min_y(p.y + 277.),
        ui.make_persistent_id("feedback"),
        Sense::hover(),
    );
    feedback.widget_info(|| WidgetInfo::labeled(Role::Status, true, format!("{title}. {text}")));
    if answer.is_some() {
        ui.ctx()
            .accesskit_node_builder(feedback.id, |node| node.set_live(accesskit::Live::Polite));
    }
}

fn pair(a: &str, b: &str) -> [Card; 2] {
    [a, b].map(|s| parse_card(s).expect("lesson card"))
}

pub(in crate::desktop) fn cards() -> (&'static [Card], [Card; 2]) {
    static BOARD: std::sync::LazyLock<Vec<Card>> =
        std::sync::LazyLock::new(|| (CATCH.spot)().cards().expect("lesson board"));
    (&BOARD, pair("Qd", "Qc"))
}

fn table(ui: &Ui, r: Rect, bet: i32) {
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
    center(22., &format!("Opponent  ·  bets {bet} bb"), TEXT);
    let kings = pair("Kh", "Ks");
    let bluff = pair("3d", "3s");
    cards(x - 77., 42., &kings);
    cards(x + 77., 42., &bluff);
    readout(ui, r.with_max_y(y + 143.), "opponent", || {
        format!(
            "Opponent bets {bet} big blinds. Three kings with {}, or a bluff with {}.",
            card_names(&kings),
            card_names(&bluff)
        )
    });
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
    let pot = 10 + bet;
    center(161., &format!("Pot  {pot} bb"), TEXT);
    cards(x, 178., board);
    readout(
        ui,
        rect(r.left(), y + 143., r.width(), 105.),
        "board",
        || {
            format!(
                "Pot {pot} big blinds. The board shows {}.",
                card_names(board)
            )
        },
    );
    cards(x, 263., &queens);
    readout(ui, r.with_min_y(y + 263.), "hand", || {
        format!(
            "You hold {}. {bet} big blinds to call.",
            card_names(&queens)
        )
    });
    center(342., &format!("You  ·  {bet} bb to call"), MINT);
}
