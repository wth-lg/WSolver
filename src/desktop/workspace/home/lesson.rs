use super::*;
use std::sync::LazyLock;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) enum Topic {
    #[default]
    River,
    Turn,
    Flop,
}

impl Topic {
    fn lesson(self) -> &'static library::Lesson {
        library::HOME_LESSONS[self as usize]
    }

    fn question(self) -> &'static str {
        match self {
            Self::River => "How often must you win to break even?",
            Self::Turn => "How many river cards put you ahead?",
            Self::Flop => "How many cards make a straight or flush on the turn?",
        }
    }

    fn table(self) -> &'static table::Table {
        static TABLES: LazyLock<[table::Table; 3]> = LazyLock::new(|| {
            [
                table::Table::new(Topic::River.lesson(), None),
                table::Table::new(Topic::Turn.lesson(), Some("9h7h")),
                table::Table::new(Topic::Flop.lesson(), Some("QhJh")),
            ]
        });
        &TABLES[self as usize]
    }
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    busy: bool,
    launch: Option<Topic>,
    primary: bool,
) -> Option<&'static library::Lesson> {
    let p = ui.painter();
    p.rect_filled(r, 18, rgb(19, 38, 46));
    outline(ui, r, 18, rgb(39, 77, 81));
    let pad = (r.width() * 0.04).min(36.);
    let x = r.left() + pad;
    let tabs = rect(x + 144., r.top() + 18., r.width() - 2. * pad - 144., 40.);
    heading(ui, pos2(x, tabs.center().y), "Lesson preview", 17., TEXT);
    if let Some(topic) = launch {
        ui.data_mut(|d| d.insert_temp(ui.make_persistent_id("home lesson"), topic));
    }
    readout(ui, rect(x, tabs.top(), 144., 40.), "preview title", || {
        "Lesson preview".into()
    });
    let topic = select(ui, tabs);
    let area = r
        .with_min_y(tabs.bottom() + 8.)
        .with_max_y(r.bottom() - 16.);
    let art = area
        .with_min_x(r.center().x + 4.)
        .with_max_x(r.right() - 14.);
    table::draw(ui, art, topic.table());

    let (step, hand) = match topic {
        Topic::River => (
            "RIVER   ·   3 steps",
            "You hold two queens. Calling costs 10 big blinds (bb). The pot holds 20 bb including the bet.",
        ),
        Topic::Turn => (
            "TURN   ·   1 question",
            "You hold nine-seven. Your opponent bets their last 6 big blinds (bb) with a pair of kings.",
        ),
        Topic::Flop => (
            "FLOP   ·   1 question",
            "You hold queen-jack of hearts. Your opponent bets their last 12 big blinds (bb) with three nines.",
        ),
    };
    let width = art.left() - x - 12.;
    let scale = (area.height() / 320.).clamp(0.88, 1.14).min(width / 312.);
    let title = p.layout(topic.question().into(), bold(28. * scale), TEXT, width);
    let copy = p.layout(hand.into(), FontId::proportional(17. * scale), TEXT, width);
    let height = (area.height() - 32.).min(302.);
    let gap = (height - 18. - title.size().y - copy.size().y - 44.) / 3.1;
    let y = area.center().y - height * 0.5;
    heading(ui, pos2(x, y + 9.), step, 14., MINT);
    let top = y + 18. + gap;
    p.galley(pos2(x, top + title.size().y + gap * 0.7), copy, TEXT);
    p.galley(pos2(x, top), title, TEXT);
    readout(
        ui,
        area.with_max_x(x + width).with_max_y(y + height - 44.),
        "preview prompt",
        || format!("{step}. {} {hand}", topic.question()),
    );
    if topic == Topic::River {
        readout(ui, art, "preview cards", || {
            let (board, hand) = library::first::cards();
            format!(
                "Opponent has two face-down cards. The board shows {}. You hold {}. 10 big blinds to call.",
                card_names(board),
                card_names(&hand)
            )
        });
    }
    let start = start_button(ui, rect(x, y + height - 44., 170., 44.), primary) || launch.is_some();
    let solve = match topic {
        Topic::River => library::first::walkthrough(ui, start, busy, "Start lesson"),
        Topic::Turn | Topic::Flop => quiz(ui, topic, start, busy),
    };
    solve.then(|| topic.lesson())
}

fn select(ui: &Ui, tabs: Rect) -> Topic {
    let id = ui.make_persistent_id("home lesson");
    let mut selected = ui.data(|d| d.get_temp::<Topic>(id)).unwrap_or_default();
    let p = ui.painter();
    p.rect_filled(tabs, 10, WELL);
    let w = (tabs.width() - 6.) / 3.;
    for topic in [Topic::River, Topic::Turn, Topic::Flop] {
        let name = topic.lesson().title;
        let bounds = rect(
            tabs.left() + 3. + topic as usize as f32 * w,
            tabs.top() + 3.,
            w,
            34.,
        );
        let b = hit(ui, bounds, name);
        if b.clicked() && selected != topic {
            selected = topic;
            ui.data_mut(|d| d.insert_temp(id, topic));
            ui.ctx().request_discard("Change lesson");
        }
        let active = selected == topic;
        b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, name));
        if active || b.hovered() {
            p.rect_filled(bounds, 8, if active { rgb(33, 87, 85) } else { PANEL });
        }
        if b.has_focus() {
            outline(ui, bounds, 8, TEXT);
        }
        p.text(
            bounds.center(),
            Align2::CENTER_CENTER,
            name,
            bold(15.),
            if active { MINT } else { TEXT },
        );
    }
    selected
}

fn start_button(ui: &Ui, cta: Rect, primary: bool) -> bool {
    let p = ui.painter();
    let action = control(ui, cta, "Start lesson", primary);
    let ink = if primary { INK } else { TEXT };
    heading(
        ui,
        cta.left_center() + vec2(20., 0.),
        "Start lesson",
        16.,
        ink,
    );
    p.arrow(
        cta.right_center() - vec2(40., 0.),
        vec2(19., 0.),
        Stroke::new(2., ink),
    );
    action
}

fn control(ui: &Ui, bounds: Rect, name: &str, accent: bool) -> bool {
    let b = hit(ui, bounds, name);
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let fill = if accent { MINT } else { rgb(34, 44, 60) };
    let hot = b.hovered() || b.has_focus();
    let p = ui.painter();
    p.rect_filled(
        bounds,
        9,
        if hot {
            fill.lerp_to_gamma(TEXT, 0.14)
        } else {
            fill
        },
    );
    if !accent {
        outline(ui, bounds, 9, LINE);
    }
    if b.has_focus() {
        outline(ui, bounds.expand(3.), 12, TEXT);
    }
    b.clicked()
}

pub(super) fn choice(ui: &Ui, bounds: Rect, name: &str, accent: bool) -> bool {
    let clicked = control(ui, bounds, name, accent);
    ui.painter().text(
        bounds.center(),
        Align2::CENTER_CENTER,
        name,
        bold(15.),
        if accent { INK } else { TEXT },
    );
    clicked
}

fn quiz(ui: &Ui, topic: Topic, start: bool, busy: bool) -> bool {
    let id = ui.make_persistent_id(("draw lesson", topic.lesson().title));
    let mut answer = if start {
        None
    } else if let Some(saved) = ui.data(|d| d.get_temp::<Option<usize>>(id)) {
        saved
    } else {
        return false;
    };
    let modal = Modal::new(id)
        .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| question(ui, topic, &mut answer, busy));
    let close = modal.should_close();
    ui.data_mut(|d| {
        if close || modal.inner {
            d.remove::<Option<usize>>(id);
        } else {
            d.insert_temp(id, answer);
        }
    });
    modal.inner && !close
}

fn question(ui: &mut Ui, topic: Topic, answer: &mut Option<usize>, busy: bool) -> bool {
    let (prompt, hint, choices, correct, feedback) = match topic {
        Topic::Turn => (
            "Your nine-seven faces a pair of kings. The river is the last shared card. Count each card that wins you the hand as one out.",
            "Your cards are at the bottom. Both players can use the cards in the middle. The best five-card hand wins.",
            ["1 out", "4 outs", "8 outs"],
            1,
            [
                "Count each suit separately. A single rank can give you more than one out.",
                "Any six gives you a straight from five to nine. You win on 4 of the 44 unseen cards. Calling 6 bb for a final pot of 24 bb needs 1 win in 4, so folding saves chips.",
                "Look at the gap between the five and the seven. A pair of nines or sevens would still lose to kings.",
            ],
        ),
        Topic::Flop => (
            "You have queen-jack of hearts against three nines. The turn is the next shared card.",
            "A straight needs five ranks in a row. A flush needs five cards of one suit. Use your cards and the shared board.",
            ["8 cards", "17 cards", "15 cards"],
            2,
            [
                "That counts the straight draw. You also have four hearts between your hand and the board.",
                "Some hearts complete both draws. Count each of those cards only once.",
                "Four eights and four kings make a straight. Nine hearts make a flush. The eight and king of hearts do both, giving 15 of 45 cards. Even a flush can lose. The three of hearts gives your opponent a full house.",
            ],
        ),
        Topic::River => unreachable!(),
    };
    let (_, r) = ui.allocate_space(vec2(810., 478.));
    heading(ui, r.min + vec2(0., 18.), topic.lesson().title, 24., TEXT);
    if choice(
        ui,
        rect(r.right() - 88., r.top(), 88., 36.),
        "Cancel",
        false,
    ) {
        ui.close();
    }
    table::draw(ui, rect(r.left(), r.top() + 48., 324., 352.), topic.table());
    let x = r.left() + 358.;
    let y = r.top() + 62.;
    let p = ui.painter();
    let text = |top, s: &str, font, color| {
        let galley = p.layout(s.into(), font, color, r.right() - x);
        p.galley(pos2(x, top), galley, color);
    };
    text(y, topic.question(), bold(23.), TEXT);
    text(y + 68., prompt, FontId::proportional(16.), TEXT);
    for (i, title) in choices.into_iter().enumerate() {
        let bounds = rect(x + i as f32 * 154., y + 145., 144., 42.);
        if choice(ui, bounds, title, *answer == Some(i)) {
            *answer = Some(i);
            ui.ctx().request_discard("Answer lesson");
        }
    }
    p.hline(r.x_range(), r.bottom() - 64., Stroke::new(1., LINE));
    let bottom = r.bottom() - 42.;
    if let Some(i) = *answer {
        let right_answer = i == correct;
        let (status, col) = if right_answer {
            ("Correct", MINT)
        } else {
            ("Try another count", GOLD)
        };
        heading(ui, pos2(x, y + 220.), status, 17., col);
        text(y + 239., feedback[i], FontId::proportional(16.), TEXT);
        if choice(ui, rect(r.left(), bottom, 112., 42.), "Try again", false) {
            *answer = None;
            ui.ctx().request_discard("Retry lesson");
        } else if right_answer {
            if busy {
                right(
                    ui,
                    pos2(r.right(), bottom + 21.),
                    "A solve is running. Wait for it to finish.",
                    15.,
                    MUTED,
                );
            } else {
                right(
                    ui,
                    pos2(r.right() - 176., bottom + 21.),
                    "Solving replaces your current Study setup.",
                    15.,
                    TEXT,
                );
                return choice(
                    ui,
                    rect(r.right() - 156., bottom, 156., 42.),
                    "Solve in Study",
                    true,
                );
            }
        }
    } else {
        heading(ui, pos2(x, y + 220.), "How to read the hand", 17., MINT);
        text(y + 239., hint, FontId::proportional(16.), TEXT);
        label(
            ui,
            pos2(r.left(), bottom + 21.),
            "Choose an answer to see why. Your current Study stays open.",
            15.,
            MUTED,
        );
    }
    false
}
