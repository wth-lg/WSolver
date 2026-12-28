mod answer;

use super::Question;
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;

const CLOSE: f32 = 0.01;
const MOVES: [&str; 2] = ["Fold", "Call"];
const BACK: &str = "Back to Ready cash";

#[derive(Clone, Copy)]
enum Page {
    Ask(usize),
    Reveal(usize, usize),
    Recap(Option<usize>),
    Answer(usize),
}

pub struct Drill {
    hands: Vec<Question>,
    first: Vec<usize>,
    page: Page,
    opened: Option<u64>,
}

impl Drill {
    pub(super) fn new(hands: Vec<Question>) -> Self {
        Self {
            hands,
            first: Vec::new(),
            page: Page::Ask(0),
            opened: None,
        }
    }

    // Escape, the backdrop and the detail button all go up one level.
    pub fn back_to_recap(&mut self, ui: &Ui) -> bool {
        let Page::Answer(i) = self.page else {
            return false;
        };
        self.go(ui, Page::Recap(Some(i)));
        true
    }

    fn go(&mut self, ui: &Ui, page: Page) {
        self.page = page;
        self.opened = None;
        ui.ctx().request_discard("Show the next practice step");
    }
}

pub fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

pub(in super::super) fn cards(ui: &Ui, p: Pos2, cards: &[Card], width: f32) {
    for (i, &c) in cards.iter().enumerate() {
        card(
            ui,
            rect(p.x + i as f32 * (width + 7.), p.y, width, width * 1.36),
            c,
        );
    }
}

pub fn show(ui: &mut Ui, r: Rect, family: &str, drill: Option<&mut Drill>) {
    let p = r.min;
    heading(ui, p + vec2(0., 20.), "Facing a bet", 26., TEXT);
    let info = format!("{family}   ·   20 bb heads-up   ·   No rake");
    label(ui, p + vec2(188., 20.), &info, 16., MUTED);
    readout(ui, r.with_max_y(p.y + 40.), "family", || {
        format!("Facing a bet. {info}")
    });
    let title = if matches!(drill.as_deref().map(|d| d.page), Some(Page::Answer(_))) {
        "Back to recap"
    } else {
        BACK
    };
    let back = button_response(ui, rect(r.right() - 182., p.y, 182., 40.), title, None);
    back.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    let repeat = repeating(ui);
    if back.clicked() && !repeat {
        ui.close();
        return;
    }
    let Some(d) = drill else {
        let msg = "Checking saved prices for four flops…";
        heading(ui, p + vec2(0., 100.), msg, 19., MINT);
        readout(ui, r, "checking", || msg.into());
        return;
    };
    let frame = ui.ctx().cumulative_frame_nr();
    let step = *d.opened.get_or_insert(frame);
    let focus = step == frame;
    let active = !focus && !repeat;
    let i = match d.page {
        Page::Ask(i) | Page::Reveal(i, _) => i,
        Page::Answer(i) => {
            if focus {
                back.request_focus();
            }
            answer::show(ui, r, i, &d.hands[i], d.first[i]);
            return;
        }
        Page::Recap(selected) => {
            // A held Escape must not close the drill on the next frame.
            let held_escape = selected.is_some()
                && repeat
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if let Some(page) = recap(ui, r, d, focus || held_escape, selected, &back)
                && active
            {
                d.go(ui, page);
            }
            return;
        }
    };
    let q = &d.hands[i];
    felt(ui, r, i, q);
    let bet = q.item.pot / 2.;
    if let Page::Reveal(_, choice) = d.page {
        feedback(ui, r, q, choice);
        let done = d.first.len() == d.hands.len();
        let title = if done { "See recap" } else { "Next flop" };
        let next = keyed_button(
            ui,
            rect(r.right() - 186., r.bottom() - 47., 186., 47.),
            title,
            Some(MINT),
            ("advance", step),
        );
        next.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        if focus {
            next.request_focus();
        }
        if active && next.clicked() {
            d.go(
                ui,
                if done {
                    Page::Recap(None)
                } else {
                    Page::Ask(i + 1)
                },
            );
        }
        return;
    }
    heading(ui, p + vec2(0., 375.), "What would you do?", 22., TEXT);
    let note = "We show each flop once, even when bets are rare. Your cards reflect how often each hand faces this bet.";
    label(ui, p + vec2(0., 548.), note, 15., MUTED);
    readout(ui, r.with_min_y(p.y + 526.), "draw", || note.into());
    for (a, key) in [Key::Num1, Key::Num2].into_iter().enumerate() {
        let title = if a == 0 {
            "1   Fold".into()
        } else {
            format!("2   Call {bet} bb")
        };
        let b = keyed_button(
            ui,
            rect(p.x + a as f32 * 455., p.y + 412., 435., 66.),
            &title,
            None,
            ("answer", step, a),
        );
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
        if focus && a == 0 {
            b.request_focus();
        }
        if active
            && (b.clicked()
                || ui.input_mut(|input| input.focused && input.consume_key(Modifiers::NONE, key)))
        {
            if i == d.first.len() {
                d.first.push(a);
            }
            d.go(ui, Page::Reveal(i, a));
            break;
        }
    }
}

fn preflop(q: &Question) -> &'static str {
    if q.item.id.starts_with("raise-") {
        "You raised to 2.5 bb. Big blind called"
    } else {
        "You limped. Big blind checked"
    }
}

fn felt(ui: &Ui, r: Rect, i: usize, q: &Question) {
    let p = r.min;
    let bet = q.item.pot / 2.;
    let line = preflop(q);
    let progress = format!("Flop {} of 4", i + 1);
    heading(ui, p + vec2(0., 82.), &progress, 20., MINT);
    let caption = format!("{line}. Big blind bets half pot.");
    label(ui, p + vec2(154., 82.), &caption, 17., TEXT);
    let felt = rect(p.x, p.y + 113., r.width(), 210.);
    ui.painter().rect_filled(felt, 14, rgb(18, 48, 52));
    for (x, title, row) in [
        (28., "Flop", q.board.as_slice()),
        (328., "Your hand  ·  Button", q.hand.cards.as_slice()),
    ] {
        heading(ui, felt.min + vec2(x, 36.), title, 16., MINT);
        cards(ui, felt.min + vec2(x, 65.), row, 80.);
    }
    let pot = format!("Pot now   {} bb", q.item.pot + bet);
    let cost = format!("{bet} bb to call");
    let stack = format!("You have {} bb behind", q.item.stack);
    let bb = format!("Big blind has {} bb behind", q.item.stack - bet);
    for (y, s, size, col) in [
        (40., &pot, 21., TEXT),
        (80., &cost, 25., GOLD),
        (132., &stack, 16., TEXT),
        (161., &bb, 16., TEXT),
    ] {
        heading(ui, felt.min + vec2(573., y), s, size, col);
    }
    readout(
        ui,
        r.with_min_y(p.y + 54.).with_max_y(felt.bottom()),
        "question",
        || {
            format!(
                "{progress}. {caption} Board {}. You are the button with {}. {pot}. {cost}. {stack}. {bb}.",
                card_names(&q.board),
                card_names(&q.hand.cards)
            )
        },
    );
}

fn amount(v: f32) -> String {
    if v != 0. && v.abs() < 0.000001 {
        format!("{v:.2e}")
    } else if v != 0. && v.abs() < 0.011 {
        format!("{v:.6}")
    } else {
        format!("{v:.3}")
    }
}

fn frequency(f: f64) -> String {
    match f {
        f if f > 0. && f < 0.001 => "<0.1%".into(),
        f if f < 1. && f > 0.999 => ">99.9%".into(),
        f => format!("{:.1}%", f * 100.),
    }
}

fn feedback(ui: &Ui, r: Rect, q: &Question, choice: usize) {
    let p = r.min;
    let h = &q.hand;
    let loss = h.loss(choice);
    let played = ["You folded", "You called"][choice];
    let summary = if loss == 0. {
        let grade = if h.loss(1 - choice) <= CLOSE {
            "Both moves are close"
        } else {
            "Best EV"
        };
        format!("{played}   ·   {grade}   ·   0 bb lost")
    } else {
        let other = ["Calling", "Folding"][choice];
        let close = if loss <= CLOSE { "Close   ·   " } else { "" };
        format!(
            "{played}   ·   {close}{other} was worth {} bb more",
            amount(loss)
        )
    };
    heading(
        ui,
        p + vec2(0., 361.),
        &summary,
        21.,
        if loss <= CLOSE { MINT } else { GOLD },
    );
    let mut lines = vec![summary];
    for (a, name) in MOVES.iter().enumerate() {
        let freq = frequency(h.frequency[a].into());
        let text = format!(
            "{name}   ·   {freq} of plays   ·   EV {} bb",
            amount(h.ev[a])
        );
        let tile = rect(p.x + a as f32 * 455., p.y + 392., 435., 59.);
        ui.painter().rect_filled(tile, 9, WELL);
        if a == choice {
            outline(ui, tile, 9, MINT);
        }
        heading(ui, tile.left_center() + vec2(18., 0.), &text, 17., TEXT);
        lines.push(text);
    }
    let why = "The mix shows how often the model plays each move with your cards. EV is the average net gain from here.";
    let detail = format!(
        "A call costs {} bb. Its EV already includes that cost. Folding gives up the pot.",
        q.item.pot / 2.
    );
    let gap = format!(
        "Saved strategy   ·   Gap {:.4}% of the starting pot",
        q.item.gap_pct
    );
    label(ui, p + vec2(0., 483.), why, 15., TEXT);
    label(ui, p + vec2(0., 507.), &detail, 15., TEXT);
    label(ui, p + vec2(0., 573.), &gap, 14., MUTED);
    readout(ui, r.with_min_y(p.y + 335.), "prices", || {
        format!("{}. {why} {detail} {gap}", lines.join(". "))
    });
}

fn recap(
    ui: &Ui,
    r: Rect,
    d: &Drill,
    mut focus: bool,
    selected: Option<usize>,
    back: &Response,
) -> Option<Page> {
    let p = r.min;
    let mean = d
        .hands
        .iter()
        .zip(&d.first)
        .map(|(q, &a)| f64::from(q.hand.loss(a)))
        .sum::<f64>()
        / d.first.len() as f64;
    let title = format!(
        "First pass   ·   4 decisions   ·   {} bb average loss",
        amount(mean as f32)
    );
    heading(ui, p + vec2(0., 90.), &title, 22., MINT);
    for (x, name) in [
        (18., "Flop"),
        (183., "Your hand"),
        (301., "Your move"),
        (418., "EV loss"),
    ] {
        heading(ui, p + vec2(x, 152.), name, 15., MUTED);
    }
    let note = if d
        .hands
        .iter()
        .zip(&d.first)
        .any(|(q, &a)| q.hand.loss(a) > CLOSE)
    {
        "Retry any hand that cost more than 0.01 bb. Your first answers stay here until you leave this set."
    } else {
        "Every choice was within 0.01 bb of the best move. Go back to Ready cash for another set."
    };
    label(ui, p + vec2(0., 564.), note, 16., MUTED);
    readout(
        ui,
        r.with_min_y(p.y + 58.).with_max_y(p.y + 155.),
        "average",
        || format!("{title}. {note}"),
    );
    for (i, (q, &a)) in d.hands.iter().zip(&d.first).enumerate() {
        let row = rect(p.x, p.y + 176. + i as f32 * 86., r.width(), 78.);
        ui.painter().rect_filled(row, 9, WELL);
        cards(ui, row.min + vec2(18., 10.), &q.board, 42.);
        cards(ui, row.min + vec2(183., 10.), &q.hand.cards, 42.);
        let loss = q.hand.loss(a);
        let value = format!("{} bb", amount(loss));
        heading(ui, row.left_center() + vec2(301., 0.), MOVES[a], 17., TEXT);
        heading(
            ui,
            row.left_center() + vec2(418., 0.),
            &value,
            17.,
            if loss > CLOSE { GOLD } else { MINT },
        );
        readout(ui, row.with_max_x(row.left() + 542.), ("first", i), || {
            format!(
                "Board {}. Your hand {}. {}. Loss {value}.",
                card_names(&q.board),
                card_names(&q.hand.cards),
                MOVES[a]
            )
        });
        let study = keyed_button(
            ui,
            rect(row.left() + 548., row.top() + 17., 173., 44.),
            "Study this answer",
            None,
            ("study answer", d.opened, i),
        );
        study.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "Study this answer, hand {}. {}",
                    i + 1,
                    card_names(&q.hand.cards)
                ),
            )
        });
        if focus && selected == Some(i) {
            study.request_focus();
            focus = false;
        }
        if study.clicked() {
            return Some(Page::Answer(i));
        }
        if loss > CLOSE {
            let title = format!("Retry hand {}", i + 1);
            let b = button_response(
                ui,
                rect(row.right() - 154., row.top() + 17., 136., 44.),
                &title,
                None,
            );
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            if focus && selected.is_none() {
                b.request_focus();
                focus = false;
            }
            if b.clicked() {
                return Some(Page::Ask(i));
            }
        }
    }
    if focus {
        back.request_focus();
    }
    None
}
