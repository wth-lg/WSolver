use super::*;
use std::sync::LazyLock;

#[derive(Clone, Copy, Default, PartialEq)]
pub(in super::super) enum Topic {
    #[default]
    River,
    Turn,
    Flop,
}

impl Topic {
    pub(in super::super) const fn lesson(self) -> &'static library::Lesson {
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
    p.rect_filled(r, 18, rgb(18, 35, 44));
    outline(ui, r, 18, rgb(40, 78, 84));
    let pad = (r.width() * 0.043).min(36.);
    let x = r.left() + pad;
    let tabs = rect(x + 148., r.top() + 18., r.width() - 2. * pad - 148., 42.);
    heading(ui, pos2(x, tabs.center().y), "Guided lessons", 18., TEXT);
    if let Some(topic) = launch {
        ui.data_mut(|d| d.insert_temp(ui.make_persistent_id("home lesson"), topic));
    }
    readout(ui, rect(x, tabs.top(), 140., 40.), "preview title", || {
        "Guided lessons".into()
    });
    let topic = select(ui, tabs);
    let area = r
        .with_min_y(tabs.bottom() + 16.)
        .with_max_y(r.bottom() - 20.);
    let art = area
        .with_min_x(r.center().x + 2.)
        .with_max_x(r.right() - 20.);
    table::draw(ui, art, topic.table());

    let (step, hand) = match topic {
        Topic::River => (
            "River   ·   3 steps",
            "You have two queens. Your opponent’s bet brings the pot to 20 big blinds (bb). It costs 10 bb to call.",
        ),
        Topic::Turn => (
            "Turn   ·   1 question",
            "You hold nine-seven. Your opponent has a pair of kings and bets their last 6 big blinds (bb).",
        ),
        Topic::Flop => (
            "Flop   ·   1 question",
            "You hold queen-jack of hearts. Your opponent has three nines and bets their last 12 big blinds (bb).",
        ),
    };
    let width = art.left() - x - 10.;
    let wide = width >= 330. && area.height() >= 320.;
    let title = p.layout(
        topic.question().into(),
        bold(if wide { 34. } else { 28. }),
        TEXT,
        width,
    );
    let body = rgb(198, 215, 222);
    let font = if wide { 19. } else { 16. };
    let mut copy = text::LayoutJob::simple(hand.into(), FontId::proportional(font), body, width);
    copy.sections[0].format.line_height = Some(font * 1.35);
    let copy = p.layout_job(copy);
    let height = area.height().min(332.) - 10.;
    let space = (height - 18. - title.size().y - copy.size().y - 46.) / 3.;
    let y = area.center().y - height * 0.5;
    heading(ui, pos2(x, y + 9.), step, 16., MINT);
    let top = y + 18. + space * 0.95;
    p.galley(pos2(x, top + title.size().y + space * 0.85), copy, body);
    p.galley(pos2(x, top), title, TEXT);
    readout(
        ui,
        rect(x, y, width, height - 46.),
        "preview prompt",
        || format!("{step}. {} {hand}", topic.question()),
    );
    let start = start_button(
        ui,
        rect(x, y + height - 46., if primary { 210. } else { 180. }, 46.),
        primary,
    ) || launch.is_some();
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
            w - 1.,
            36.,
        );
        if option(ui, bounds, name, selected == topic) {
            selected = topic;
            ui.data_mut(|d| d.insert_temp(id, topic));
            ui.ctx().request_discard("Change lesson");
        }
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
    let p = ui.painter();
    p.rect_filled(
        bounds,
        9,
        if b.is_pointer_button_down_on() {
            fill.gamma_multiply(0.85)
        } else if b.hovered() {
            fill.lerp_to_gamma(TEXT, 0.10)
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
    let restore = id.with("restore");
    if ui.data_mut(|d| d.remove_temp::<()>(restore)).is_some() {
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Start lesson")));
    }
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
        .show(ui.ctx(), |ui| question(ui, topic, &mut answer, busy, start));
    let close = modal.should_close();
    if close && !ui.input(|i| i.pointer.any_click()) {
        ui.data_mut(|d| d.insert_temp(restore, ()));
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| {
        if close || modal.inner {
            d.remove::<Option<usize>>(id);
        } else {
            d.insert_temp(id, answer);
        }
    });
    modal.inner && !close
}

fn question(
    ui: &mut Ui,
    topic: Topic,
    answer: &mut Option<usize>,
    busy: bool,
    start: bool,
) -> bool {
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
        if start && i == 0 && !ui.input(|i| i.pointer.any_click()) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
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
