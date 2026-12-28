use super::{
    super::practice::{cards, repeating},
    Pair,
};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Clone, Copy)]
enum Page {
    First,
    Second(usize),
    Compare([usize; 2]),
}

pub struct Lesson {
    pair: Pair,
    page: Page,
    opened: Option<u64>,
}

impl Lesson {
    pub(super) fn new(pair: Pair) -> Self {
        Self {
            pair,
            page: Page::First,
            opened: None,
        }
    }
}

pub fn show(ui: &mut Ui, r: Rect, lesson: Option<&mut Lesson>) {
    let p = r.min;
    heading(ui, p + vec2(0., 20.), "Two river hands", 26., TEXT);
    let context = "Limped pot   ·   20 bb heads-up   ·   No rake";
    label(ui, p + vec2(236., 20.), context, 16., MUTED);
    readout(ui, r.with_max_y(p.y + 40.), "river title", || {
        format!("Two river hands. {context}")
    });
    let repeat = repeating(ui);
    if button(
        ui,
        rect(r.right() - 182., p.y, 182., 40.),
        "Back to Ready cash",
        None,
    ) && !repeat
    {
        ui.close();
        return;
    }
    let Some(lesson) = lesson else {
        let message = "Checking the saved river…";
        heading(ui, p + vec2(0., 100.), message, 19., MINT);
        readout(ui, r, "river progress", || message.into());
        return;
    };
    let frame = ui.ctx().cumulative_frame_nr();
    let step = *lesson.opened.get_or_insert(frame);
    let focus = step == frame;
    let pair = &lesson.pair;
    let next = if let Page::Compare(answers) = lesson.page {
        reveal(ui, r, pair, answers);
        let again = button_response(
            ui,
            rect(r.right() - 185., r.bottom() - 46., 185., 46.),
            "Try again",
            Some(MINT),
        );
        again.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Try again"));
        if focus {
            again.request_focus();
        }
        again.clicked().then_some(Page::First)
    } else {
        let i = usize::from(matches!(lesson.page, Page::Second(_)));
        question(ui, r, pair, i);
        let mut next = None;
        for (a, key) in [Key::Num1, Key::Num2].into_iter().enumerate() {
            let title = if a == 0 {
                "1   Fold".into()
            } else {
                format!("2   Call {} bb", pair.cost)
            };
            let b = keyed_button(
                ui,
                rect(p.x + a as f32 * 455., p.y + 406., 435., 66.),
                &title,
                None,
                ("river choice", step, a),
            );
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            if focus && a == 0 {
                b.request_focus();
            }
            if b.clicked()
                || ui.input_mut(|input| input.focused && input.consume_key(Modifiers::NONE, key))
            {
                next = Some(if let Page::Second(first) = lesson.page {
                    Page::Compare([first, a])
                } else {
                    Page::Second(a)
                });
            }
        }
        next
    };
    if !focus
        && !repeat
        && let Some(page) = next
    {
        lesson.page = page;
        lesson.opened = None;
        ui.ctx().request_discard("Change river question");
    }
}

fn question(ui: &Ui, r: Rect, pair: &Pair, i: usize) {
    let p = r.min;
    let step = format!("Hand {} of 2", i + 1);
    let line = "You limped. Both checked the flop. You called the big blind’s 1 bb turn bet.";
    heading(ui, p + vec2(0., 86.), &step, 20., MINT);
    label(ui, p + vec2(152., 86.), line, 16., TEXT);
    let felt = rect(p.x, p.y + 118., r.width(), 196.);
    ui.painter().rect_filled(felt, 14, rgb(18, 48, 52));
    let hand = pair.hands[i].cards;
    for (x, title, row) in [
        (24., "River", pair.board.as_slice()),
        (450., "Your hand  ·  Button", hand.as_slice()),
    ] {
        heading(ui, felt.min + vec2(x, 34.), title, 17., MINT);
        cards(ui, felt.min + vec2(x, 65.), row, 72.);
    }
    let bet = format!("Big blind bets {} bb", pair.cost);
    let pot = format!("Pot now   {} bb", pair.pot);
    let cost = format!("{} bb to call", pair.cost);
    for (y, s, size, col) in [
        (48., &bet, 18., TEXT),
        (93., &pot, 19., TEXT),
        (142., &cost, 26., GOLD),
    ] {
        heading(ui, felt.min + vec2(655., y), s, size, col);
    }
    let prompt = "Would you call with this hand?";
    heading(ui, p + vec2(0., 363.), prompt, 23., TEXT);
    readout(
        ui,
        r.with_min_y(p.y + 60.).with_max_y(p.y + 390.),
        "blind river",
        || {
            format!(
                "{step}. {line} Board {}. You are the button with {}. {bet}. {pot}. {cost}. {prompt}",
                card_names(&pair.board),
                card_names(&hand)
            )
        },
    );
    let note = "Two chosen hands. See both results after your second choice. This exercise leaves Study and scores unchanged.";
    label(ui, p + vec2(0., 543.), note, 15., MUTED);
    readout(ui, r.with_min_y(p.y + 510.), "river scope", || note.into());
}

fn reveal(ui: &Ui, r: Rect, pair: &Pair, answers: [usize; 2]) {
    let p = r.min;
    cards(ui, p + vec2(0., 72.), &pair.board, 46.);
    let final_pot = pair.pot + pair.cost;
    let price = format!(
        "Call {} bb into {} bb for a final pot of {final_pot} bb.",
        pair.cost, pair.pot
    );
    let threshold = format!(
        "You need {:.1}% of the pot to break even.",
        100. * pair.cost / final_pot
    );
    heading(ui, p + vec2(294., 88.), &price, 19., TEXT);
    heading(ui, p + vec2(294., 121.), &threshold, 20., GOLD);
    readout(
        ui,
        r.with_min_y(p.y + 60.).with_max_y(p.y + 148.),
        "river price",
        || format!("Board {}. {price} {threshold}", card_names(&pair.board)),
    );
    for (i, (hand, answer)) in pair.hands.iter().zip(answers).enumerate() {
        let panel = rect(p.x + i as f32 * 455., p.y + 166., 435., 205.);
        ui.painter().rect_filled(panel, 12, WELL);
        let q = panel.min;
        cards(ui, q + vec2(19., 18.), &hand.cards, 52.);
        let best = usize::from(hand.delta > 0.);
        let verdict = ["Model favors Fold", "Model favors Call"][best];
        let choice = ["You folded", "You called"][answer];
        let loss = if answer == best { 0. } else { hand.delta.abs() };
        let cost = format!("{choice}   ·   EV loss {loss:.3} bb");
        heading(
            ui,
            q + vec2(156., 36.),
            verdict,
            22.,
            if best == answer { MINT } else { GOLD },
        );
        label(ui, q + vec2(156., 71.), &cost, 16., TEXT);
        let share = format!("{:.2}%", hand.share * 100.);
        let delta = format!("{:+.3} bb", hand.delta);
        for (y, title, value) in [
            (126., "Showdown share", &share),
            (169., "Call minus Fold", &delta),
        ] {
            label(ui, q + vec2(20., y), title, 17., MUTED);
            right(ui, q + vec2(414., y), value, 21., TEXT);
        }
        readout(ui, panel, ("river outcome", i), || {
            format!(
                "{}. {cost}. {verdict}. Showdown share {share}. Call minus Fold {delta}.",
                card_names(&hand.cards)
            )
        });
    }
    let headline = "Same pair of fours. Same price. Why does the suit matter?";
    let nine = pair.hands[usize::from(pair.hands[1].delta > 0.)].cards[0];
    let why = format!(
        "The big blind can’t hold your nine. We count the remaining hands by how often they reach the river and bet. With the {}, a larger share of those bets comes from hands you beat. That puts you above the break-even point. Ties count half.",
        card_names(&[nine])
    );
    heading(ui, p + vec2(0., 409.), headline, 20., TEXT);
    paragraph(
        ui,
        r.with_min_y(p.y + 435.).with_max_y(p.y + 518.),
        &why,
        TEXT,
    );
    let math = format!(
        "Call minus Fold is your share of {final_pot} bb less {} bb. EV loss is what your choice gives up on average.",
        pair.cost
    );
    label(ui, p + vec2(0., 503.), &math, 15., TEXT);
    let note = format!(
        "The saved river strategy has a gap of {:.4}% of the starting pot. That measures the whole game. Either hand’s estimate can still be off.",
        pair.gap
    );
    paragraph(ui, rect(p.x, p.y + 547., 668., 49.), &note, MUTED);
    readout(
        ui,
        r.with_min_y(p.y + 390.).with_max_x(p.x + 670.),
        "river explanation",
        || format!("{headline} {why} {math} {note}"),
    );
}
