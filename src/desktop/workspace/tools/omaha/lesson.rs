//! Three Omaha high showdowns. Only the learner's progress lives in the workspace.
use super::report::cards;
use crate::desktop::paint::*;
use chop_solver::{
    cards::{Card, card_name, parse_board, suit},
    eval::evaluate,
};
use eframe::egui::*;
use std::{cmp::Ordering, sync::LazyLock};
use wsolver::equity::omaha::{Selection, best_five, parse_hand};

struct Deal {
    board: Vec<Card>,
    hands: [[Card; 4]; 2],
    best: [Selection; 2],
    names: [&'static str; 2],
    tip: &'static str,
    reason: &'static str,
}

impl Deal {
    fn new(
        board: &str,
        hands: [&str; 2],
        names: [&'static str; 2],
        tip: &'static str,
        reason: &'static str,
    ) -> Self {
        let board = parse_board(board).expect("lesson board");
        let hands = hands.map(|s| parse_hand(s).expect("lesson hand"));
        let best = hands.map(|hand| best_five(&board, hand).expect("lesson showdown"));
        Self {
            board,
            hands,
            best,
            names,
            tip,
            reason,
        }
    }

    fn winner(&self) -> Ordering {
        self.best[0].rank.cmp(&self.best[1].rank)
    }

    fn hint(&self, picked: &[Card]) -> Option<&'static str> {
        if picked.len() != 5 {
            return Some("Pick five cards in all. Choose two of yours and three from the board.");
        }
        match picked.iter().filter(|c| self.hands[0].contains(c)).count() {
            0 => Some(
                "You can’t play the board in Omaha. Replace two board cards with two of your own.",
            ),
            1 if picked.iter().all(|&c| suit(c) == suit(picked[0])) => Some(
                "That flush would use four board cards. Only three count, so you need two cards of that suit in your hand.",
            ),
            1 => Some(
                "One private card and four board cards won’t work. Trade one board card for a second private card.",
            ),
            2 if evaluate(picked) == self.best[0].rank => None,
            2 => Some(self.tip),
            _ => Some(
                "Only two of your four cards can play. Keep two, then choose three from the board.",
            ),
        }
    }
}

static DEALS: LazyLock<[Deal; 3]> = LazyLock::new(|| {
    [
        Deal::new(
            "As Ks Qs 7s 2d",
            ["Js Ah Ac 3d", "9s 8s 4c 5c"],
            ["Three aces", "Ace-high flush"],
            "One spade in your hand can’t make a flush. Try both aces with the three highest board cards.",
            "Four spades on the board can’t give you a flush with just one in your hand. Your opponent can use two spades, and a flush beats three aces.",
        ),
        Deal::new(
            "Kh 9h 6h 4h 2c",
            ["Qh 3c Th 8h", "Ah Kd Kc 7d"],
            ["King-high flush", "Three kings"],
            "You have three hearts. Use your highest two hearts and the highest three hearts on the board.",
            "Your queen and ten of hearts make a flush. The opponent’s lone ace of hearts can’t make one, even with four hearts on the board.",
        ),
        Deal::new(
            "As Kd Qc Jh Ts",
            ["Ad Ah Ks 2d", "9h 8h Td Js"],
            ["Ace-high straight", "Ace-high straight"],
            "Match two ranks in your hand to the straight on the board. Either of your aces works.",
            "Your ace and king complete the same straight as their jack and ten. Either of your aces works, so the suits don’t break the tie.",
        ),
    ]
});

#[derive(Default)]
pub struct Lesson {
    pub focus_prompt: bool,
    index: usize,
    picked: Vec<Card>,
    step: Step,
}

#[derive(Default)]
enum Step {
    #[default]
    Build,
    Hint(&'static str),
    Compare,
    Result(bool),
}

pub fn action(ui: &Ui, r: Rect, name: &str, primary: bool) -> bool {
    let b = hit(ui, r, name);
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let fill = if primary { MINT } else { rgb(34, 44, 60) };
    ui.painter().rect_filled(
        r,
        8,
        if b.hovered() {
            fill.lerp_to_gamma(TEXT, 0.12)
        } else {
            fill
        },
    );
    if b.has_focus() {
        outline(ui, r.expand(3.), 10, GOLD);
    }
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        name,
        bold(14.),
        if primary { INK } else { TEXT },
    );
    b.clicked()
}

impl Lesson {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Try Omaha").max_rect(body));
        let deal = &DEALS[self.index];
        let left = body.with_max_x(body.left() + body.width() * 0.545);
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let r = right.shrink(25.);
        // Put the prompt first in the keyboard order, including on entry from Find.
        let id = ui.make_persistent_id("feedback");

        let summary = ui.interact(
            r.with_max_y(r.top() + 148.),
            id,
            Sense::focusable_noninteractive(),
        );
        if self.focus_prompt
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            self.focus_prompt = false;
            summary.request_focus();
        }
        if summary.has_focus() {
            outline(ui, summary.rect.expand(8.), 8, GOLD);
        }
        self.table(ui, left.shrink(24.), deal);
        self.guide(ui, r, deal, &summary);
        self.choices(ui, r.with_min_y(r.bottom() - 44.), deal, &summary);
    }

    fn table(&mut self, ui: &Ui, r: Rect, d: &Deal) {
        let p = ui.painter();
        heading(ui, r.min + vec2(0., 13.), "Try Omaha", 23., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 13.),
            format!("Showdown {} of {}", self.index + 1, DEALS.len()),
            15.,
            MINT,
        );
        let w = (r.width() - 12.) / 3.;
        for i in 0..DEALS.len() {
            p.rect_filled(
                rect(r.left() + i as f32 * (w + 6.), r.top() + 40., w, 4.),
                2,
                if i <= self.index { MINT } else { LINE },
            );
        }
        let dy = (r.height() - 52.) / 3.;
        let size = ((dy - 55.) / 1.36).min((r.width() - 80.) / 5.).min(84.);
        let building = matches!(self.step, Step::Build | Step::Hint(_));
        for (row, (name, hand, need)) in [
            ("Your cards", d.hands[0].as_slice(), 2),
            ("Board", &d.board, 3),
            ("Opponent", &d.hands[1], 0),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.top() + 59. + row as f32 * dy;
            heading(ui, pos2(r.left(), y + 12.), name, 16., TEXT);
            if need != 0 {
                let n = hand.iter().filter(|c| self.picked.contains(c)).count();
                let color = match n.cmp(&need) {
                    Ordering::Less => MUTED,
                    Ordering::Equal => MINT,
                    Ordering::Greater => GOLD,
                };
                right(
                    ui,
                    pos2(r.right(), y + 12.),
                    format!("{n} of {need} selected"),
                    14.,
                    color,
                );
            }
            let pitch = size + 17.;
            let start = r.center().x - pitch * (hand.len() - 1) as f32 / 2.;
            for (i, &c) in hand.iter().enumerate() {
                let x = start + pitch * i as f32;
                let tile = rect(x - size / 2., y + 32., size, size * 1.36);
                let selected = self.picked.contains(&c);
                let short = card_name(c);
                let area = tile.with_max_y(tile.bottom() + 21.);
                if building && need != 0 {
                    let b = hit(ui, area, c);
                    b.widget_info(|| {
                        WidgetInfo::selected(
                            Role::CheckBox,
                            true,
                            selected,
                            format!("{name} {short}"),
                        )
                    });
                    if b.has_focus() || b.hovered() {
                        outline(ui, tile.expand(7.), 12, GOLD);
                    }
                    if b.clicked() {
                        self.step = Step::Build;
                        if selected {
                            self.picked.retain(|&v| v != c);
                        } else if self.picked.len() < 5 {
                            self.picked.push(c);
                        } else {
                            self.step = Step::Hint(
                                "You have five cards. Remove one before choosing another.",
                            );
                        }
                        ui.ctx().request_discard("Pick Omaha cards");
                    }
                }
                card(ui, tile, c);
                if selected {
                    p.rect_stroke(
                        tile.expand(3.),
                        9,
                        Stroke::new(3., MINT),
                        StrokeKind::Inside,
                    );
                }
                p.text(
                    pos2(x, tile.bottom() + 14.),
                    Align2::CENTER_CENTER,
                    short,
                    bold(13.),
                    if selected { MINT } else { MUTED },
                );
            }
        }
    }

    fn guide(&self, ui: &Ui, r: Rect, d: &Deal, summary: &Response) {
        let x = r.left();
        let y = r.top();
        let finished = matches!(self.step, Step::Result(_));
        let (step, title, message, ink) = match self.step {
            Step::Build => (
                "Your hand",
                "Pick your best five",
                "Select exactly two of your four cards and three from the board. Select a card again to remove it.",
                MINT,
            ),
            Step::Hint(hint) => ("Try again", "Pick your best five", hint, GOLD),
            Step::Compare => (
                "Your best five",
                "Who wins?",
                "Your five are ready. Compare them with the best hand your opponent can make using the same rule.",
                MINT,
            ),
            Step::Result(correct) => (
                if correct { "Correct" } else { "Look again" },
                match d.winner() {
                    Ordering::Greater => "You win",
                    Ordering::Less => "Opponent wins",
                    Ordering::Equal => "Split pot",
                },
                d.reason,
                if correct { MINT } else { GOLD },
            ),
        };
        heading(ui, pos2(x, y + 12.), step, 16., ink);
        heading(ui, pos2(x, y + 51.), title, 25., TEXT);
        paragraph(ui, rect(x, y + 82., r.width(), 86.), message, TEXT);
        let foot = r.bottom() - 44.;

        let mut description = format!(
            "Showdown {} of {}. {step}. {title}. {message} Your cards {}. Board {}. Opponent {}.",
            self.index + 1,
            DEALS.len(),
            names(&d.hands[0]),
            names(&d.board),
            names(&d.hands[1])
        );
        let center = rect(x, y + 163., r.width(), foot - y - 175.);
        if matches!(self.step, Step::Build | Step::Hint(_)) {
            let at = center.center().y - 85.;
            label(
                ui,
                pos2(x, at),
                format!("Your selection   ·   {} of 5", self.picked.len()),
                15.,
                MUTED,
            );
            let w = ((r.width() - 48.) / 5.).min(74.);
            for i in 0..5 {
                let tile = rect(x + i as f32 * (w + 12.), at + 23., w, w * 1.36);
                if let Some(&c) = self.picked.get(i) {
                    card(ui, tile, c);
                    let source = if d.hands[0].contains(&c) {
                        "Hand"
                    } else {
                        "Board"
                    };
                    ui.painter().text(
                        tile.center_bottom() + vec2(0., 17.),
                        Align2::CENTER_CENTER,
                        source,
                        bold(13.),
                        MUTED,
                    );
                } else {
                    ui.painter().rect_filled(tile, 7, WELL);
                    outline(ui, tile, 7, LINE);
                }
            }
            description.push_str(&format!(" Selected {}.", names(&self.picked)));
        } else {
            right(
                ui,
                r.right_top() + vec2(0., 12.),
                "2 private  +  3 board",
                14.,
                MUTED,
            );
            let rows = if finished { 2 } else { 1 };
            let h = center.height() / rows as f32;
            let w = ((r.width() - 62.) / 5.).min((h - 39.) / 1.36).min(60.);
            for i in 0..rows {
                let used = if i == 0 {
                    self.picked.clone()
                } else {
                    let s = d.best[1];
                    [s.hole.as_slice(), &s.board].concat()
                };
                let (hole, board): (Vec<_>, Vec<_>) =
                    used.into_iter().partition(|c| d.hands[i].contains(c));
                let name = format!("{}  ·  {}", ["You", "Opponent"][i], d.names[i]);
                let at = center.top() + (i as f32 + 0.5) * h - w * 0.68 - 14.;
                heading(ui, pos2(x, at), &name, 16., MINT);
                cards(ui, pos2(x, at + 22.), w, &hole, &hole);
                heading(
                    ui,
                    pos2(x + 2. * w + 16., at + 22. + w * 0.68),
                    "+",
                    17.,
                    MUTED,
                );
                cards(ui, pos2(x + 2. * w + 35., at + 22.), w, &board, &[]);
                description.push_str(&format!(
                    " {name}. Private {}. Board {}.",
                    names(&hole),
                    names(&board)
                ));
            }
        }

        summary.widget_info(|| WidgetInfo::labeled(Role::Label, true, &description));
    }

    fn choices(&mut self, ui: &Ui, r: Rect, d: &Deal, summary: &Response) {
        let x = r.left();
        let foot = r.top();
        let half = (r.width() - 10.) / 2.;
        let a = r.with_max_x(x + half);
        let b = r.with_min_x(x + half + 10.);
        match self.step {
            Step::Build | Step::Hint(_) => {
                if action(ui, b, "Check my five", true) {
                    self.step = d.hint(&self.picked).map_or(Step::Compare, Step::Hint);
                } else if action(ui, a, "Clear cards", false) {
                    self.picked.clear();
                    self.step = Step::Build;
                } else if matches!(self.step, Step::Hint(_))
                    && action(
                        ui,
                        rect(x, foot - 58., r.width(), 40.),
                        "Show my five",
                        false,
                    )
                {
                    let s = d.best[0];
                    self.picked = [s.hole.as_slice(), &s.board].concat();
                    self.step = Step::Compare;
                } else {
                    return;
                }
            }
            Step::Compare => {
                let w = (r.width() - 16.) / 3.;
                for (i, (label, guess)) in [
                    ("I win", Ordering::Greater),
                    ("They win", Ordering::Less),
                    ("We split", Ordering::Equal),
                ]
                .into_iter()
                .enumerate()
                {
                    if action(
                        ui,
                        rect(x + i as f32 * (w + 8.), foot, w, 44.),
                        label,
                        false,
                    ) {
                        self.step = Step::Result(guess == d.winner());
                        summary.request_focus();
                        ui.ctx().request_discard("Reveal Omaha winner");
                    }
                }
                return;
            }
            Step::Result(_) => {
                let last = self.index + 1 == DEALS.len();
                if action(ui, b, if last { "Play again" } else { "Next hand" }, true) {
                    self.index = (self.index + 1) % DEALS.len();
                } else if !action(ui, a, "Retry hand", false) {
                    return;
                }
                self.picked.clear();
                self.step = Step::Build;
            }
        }
        summary.request_focus();
        ui.ctx().request_discard("Update Omaha lesson");
    }
}

fn names(hand: &[Card]) -> String {
    hand.iter()
        .copied()
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ")
}
