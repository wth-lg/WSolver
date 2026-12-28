//! Two blind decisions on the same flop. Keep the Table study and draft in place.
use super::Screen;
use crate::desktop::paint::*;
use chop_solver::cards::{Card, parse_board, parse_card};
use eframe::egui::*;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::{self, Call, Fold},
    cash::{self, FoldPattern, SixMax},
};

pub(super) const OPEN: &str = "Folded cards";
const BB: f64 = 2.;
const EARLY: [[&str; 2]; 2] = [["Kc", "Jc"], ["Kd", "Jd"]];
const DRAW: [&str; 2] = ["Jd", "Td"];
const PAIR: [&str; 2] = ["Ah", "Kc"];

pub(super) struct Lesson {
    models: [SixMax; 2],
    queens: [Card; 2],
    flop: [Card; 3],
    answers: [Option<Action>; 2],
    stage: Option<u64>,
}

pub(super) fn load(cancel: &AtomicBool) -> Result<Lesson, String> {
    let price = |pattern| cash::six_max(pattern, 1, cancel)?.ok_or_else(|| "Stopped".to_owned());
    Ok(Lesson {
        models: [
            price(FoldPattern::ClubsOften)?,
            price(FoldPattern::DiamondsOften)?,
        ],
        queens: [parse_card("Qc")?, parse_card("Qd")?],
        flop: parse_board(cash::FLOP)?
            .try_into()
            .map_err(|_| "Expected a flop")?,
        answers: [None; 2],
        stage: None,
    })
}

fn line(ui: &Ui, p: Pos2, s: impl ToString, size: f32, color: Color32) {
    let text = s.to_string();
    let font = if size >= 17. {
        bold(size)
    } else {
        FontId::proportional(size)
    };
    let r = ui
        .painter()
        .text(p, Align2::LEFT_CENTER, &text, font, color);
    readout(ui, r, ("folds", p.x as i32, p.y as i32), || text.clone());
}

fn hand(ui: &Ui, p: Pos2, cards: [&str; 2]) {
    let cards = cards.map(|s| parse_card(s).unwrap());
    let r = Rect::from_center_size(p, vec2(58., 24.));
    combo(ui, r, cards);
    readout(ui, r, ("pair", p.x as i32, p.y as i32), || {
        card_names(&cards)
    });
}

pub(super) fn repeated(ui: &Ui) -> bool {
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

pub(super) fn show(
    ui: &mut Ui,
    row: Rect,
    area: Rect,
    gap: f32,
    screen: &mut Screen<Lesson>,
) -> bool {
    let ready = ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && !Popup::is_any_open(ui.ctx())
        && !ui.ctx().text_edit_focused()
        && ui.input(|i| i.focused)
        && !repeated(ui);
    if ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        || button(ui, row.with_max_x(row.left() + 145.), "Back to Table", None) && ready
    {
        return true;
    }
    let header = row.with_min_x(row.left() + 166.);
    if screen.running(
        ui,
        header,
        area,
        "Dealing the flop…",
        "Counting legal turn and river cards",
    ) {
        return false;
    }
    if let Screen::Error(error) = screen {
        line(ui, header.left_center(), error, 15., CORAL);
        return false;
    }
    if let Screen::Ready(lesson) = screen {
        line(
            ui,
            header.left_center(),
            "Folded cards    ·    Six players, one flop",
            19.,
            TEXT,
        );
        let left = area.with_max_x(area.left() + area.width() * 0.43);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        lesson.spot(ui, left.shrink(21.));
        // Scope delayed accessibility clicks to this question, including across replays.
        let first = lesson.stage.is_none();
        let id = *lesson
            .stage
            .get_or_insert_with(|| ui.ctx().cumulative_pass_nr());
        let ui = &ui.new_child(UiBuilder::new().id_salt(("folded", id)).max_rect(right));
        let r = right.shrink(22.);
        if let Some(index) = lesson.answers.iter().position(Option::is_none) {
            lesson.question(ui, r, index);
            let width = (r.width() - 14.) / 2.;
            if first {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Fold")));
            }
            for (i, (name, key, play)) in [("Fold", Key::Num1, Fold), ("Call", Key::Num2, Call)]
                .into_iter()
                .enumerate()
            {
                let b = rect(
                    r.left() + (width + 14.) * i as f32,
                    r.bottom() - 92.,
                    width,
                    54.,
                );
                let clicked = button(ui, b, name, None);
                if ready && (clicked || ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))) {
                    lesson.answers[index] = Some(play);
                    lesson.stage = None;
                    ui.ctx().request_discard("Next folded card decision");
                    break;
                }
            }
            line(
                ui,
                r.left_bottom() - vec2(0., 12.),
                "1  Fold     ·     2  Call     ·     See both results after the second choice.",
                14.,
                MUTED,
            );
        } else {
            line(
                ui,
                header.right_center() - vec2(443., 0.),
                "Other fixed folds",
                15.,
                MUTED,
            );
            for (i, (seat, cards)) in [
                ("HJ", ["2c", "2d"]),
                ("CO", ["3c", "3d"]),
                ("SB", ["4c", "4d"]),
            ]
            .into_iter()
            .enumerate()
            {
                let at = header.right_center() - vec2(307. - i as f32 * 105., 0.);
                line(ui, at, seat, 15., MUTED);
                hand(ui, at + vec2(60., 0.), cards);
            }
            lesson.compare(ui, r);
            let retry = "Play again";
            if first {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(retry)));
            }
            if button(ui, r.with_min_y(r.bottom() - 42.), retry, Some(MINT)) && ready {
                lesson.answers = [None; 2];
                lesson.stage = None;
                ui.ctx().request_discard("Replay folded cards");
            }
        }
    }
    false
}

fn fold_rates(pattern: FoldPattern) -> [u8; 2] {
    match pattern {
        FoldPattern::ClubsOften => [80, 20],
        FoldPattern::DiamondsOften => [20, 80],
    }
}

impl Lesson {
    fn spot(&self, ui: &Ui, r: Rect) {
        line(ui, r.min + vec2(0., 12.), "You   ·   Big blind", 21., TEXT);
        let pot = self.models[0].committed.iter().sum::<u32>() as f64 / BB;
        let bet = cash::BET as f64 / BB;
        let final_pot = pot + 2. * bet;
        let h = (0.18 * r.height()).min(109.);
        let felt = rect(r.left(), r.top() + 38., r.width(), h + 34.);
        ui.painter().rect_filled(felt, 12, rgb(18, 57, 58));
        let stride = (r.width() / 5.95).min(h * 0.85);
        for (i, &c) in self.queens.iter().chain(&self.flop).enumerate() {
            let dx = i as f32 - 2. + if i < 2 { -0.24 } else { 0.24 };
            card(
                ui,
                Rect::from_center_size(
                    felt.center() + vec2(dx * stride, 0.),
                    vec2(0.86 * stride, h),
                ),
                c,
            );
        }
        readout(ui, felt, "cards", || {
            format!(
                "Your hand is {}. Flop {}.",
                card_names(&self.queens),
                card_names(&self.flop)
            )
        });
        let open = self.models[0].committed[3] as f64 / BB;
        let now = pot + bet;
        let need = 100. * bet / final_pot;
        let say =
            |y, s: &str, size, color| line(ui, felt.left_bottom() + vec2(0., y), s, size, color);
        say(
            29.,
            &format!("Three folds. The button opens to {open} bb."),
            16.,
            TEXT,
        );
        say(54., "The small blind folds. You call.", 16., TEXT);
        say(
            94.,
            &format!("You check. The button bets {bet} bb."),
            19.,
            TEXT,
        );
        say(
            124.,
            &format!("Pot before the bet   {pot} bb     ·     Now   {now} bb"),
            16.,
            MUTED,
        );
        say(
            166.,
            &format!("Call {bet} bb to play for {final_pot} bb"),
            21.,
            MINT,
        );
        say(
            196.,
            &format!("Break even at {need:.2}% equity   ·   No rake"),
            16.,
            TEXT,
        );

        let note = |y, s: &str, color| line(ui, r.left_bottom() - vec2(0., y), s, 15., color);
        note(
            60.,
            "100 bb each   ·   0.5 / 1 bb blinds   ·   Toy ranges",
            BLUE,
        );
        note(33., "Fixed preflop and button play. No flop raises.", MUTED);
        note(
            11.,
            "After a call, the turn and river check through.",
            MUTED,
        );
    }

    fn question(&self, ui: &Ui, r: Rect, index: usize) {
        let p = |x, y| r.min + vec2(x, y);
        line(
            ui,
            p(0., 12.),
            [
                "Decision 1 of 2   ·   Same cards and bet",
                "Decision 2 of 2   ·   The fold rates have switched",
            ][index],
            17.,
            BLUE,
        );
        line(ui, p(0., 58.), "Would you call with queens?", 27., TEXT);
        let say = |y, s: &str| line(ui, p(0., y), s, 16., TEXT);
        say(
            106.,
            "The first player folded before the flop. They start with",
        );
        say(
            129.,
            "either hand equally often. Only their fold rates change.",
        );
        for (i, cards) in EARLY.into_iter().enumerate() {
            let x = i as f32 * (r.width() + 12.) / 2.;
            ui.painter().rect_filled(
                Rect::from_min_size(p(x, 155.), vec2((r.width() - 12.) / 2., 55.)),
                9,
                WELL,
            );
            hand(ui, p(x + 48., 182.), cards);
            line(
                ui,
                p(x + 92., 182.),
                format!("Folds {}%", fold_rates(self.models[index].pattern)[i]),
                18.,
                TEXT,
            );
        }
        let y = 226. + (r.height() - 462.) * 0.39;
        line(
            ui,
            p(0., y + 17.),
            "The button starts with four equally weighted hands",
            18.,
            TEXT,
        );
        line(ui, p(0., y + 54.), "Bets", 16., MUTED);
        hand(ui, p(102., y + 54.), PAIR);
        hand(ui, p(188., y + 54.), DRAW);
        line(ui, p(0., y + 88.), "Checks", 16., MUTED);
        hand(ui, p(102., y + 88.), ["Ah", "Kd"]);
        hand(ui, p(188., y + 88.), ["Jc", "Tc"]);
    }

    fn compare(&self, ui: &Ui, r: Rect) {
        let p = |x, y| r.min + vec2(x, y);
        line(ui, p(0., 13.), "How the fold changes your call", 24., TEXT);
        let y = |i: usize| 60. + i as f32 * (r.height() * 0.071).min(41.);
        let row = |i, title: &str| {
            line(ui, p(0., y(i)), title, 16., MUTED);
            [0.58, 0.84].map(|x| p(x * r.width(), y(i)))
        };
        let headings = row(0, "First player folds 80% with");
        for (at, m) in headings.into_iter().zip(&self.models) {
            let cards = match m.pattern {
                FoldPattern::ClubsOften => EARLY[0],
                FoldPattern::DiamondsOften => EARLY[1],
            };
            hand(ui, at + vec2(22., 0.), cards);
        }
        let moves = |i, title, actions: [Action; 2], size, color| {
            for (at, a) in row(i, title).into_iter().zip(actions) {
                line(ui, at, if a == Call { "Call" } else { "Fold" }, size, color);
            }
        };
        moves(
            1,
            "Your choice",
            self.answers.map(Option::unwrap),
            16.,
            TEXT,
        );
        moves(
            2,
            "Better move",
            self.models.each_ref().map(SixMax::best_reply),
            18.,
            MINT,
        );
        for (at, m) in row(3, "Equity facing the bet")
            .into_iter()
            .zip(&self.models)
        {
            line(
                ui,
                at,
                format!("{:.2}%", m.equity_facing_bet * 100.),
                17.,
                TEXT,
            );
        }
        for (at, m) in row(4, "Call minus fold").into_iter().zip(&self.models) {
            let delta = m.call_minus_fold() / BB;
            line(
                ui,
                at,
                format!("{delta:+.3} bb"),
                17.,
                if delta > 0. { MINT } else { GOLD },
            );
        }
        // Each possible first fold leaves exactly one equally weighted betting combo.
        for (i, (title, cards)) in [("Draw among bets", DRAW), ("Top pair among bets", PAIR)]
            .into_iter()
            .enumerate()
        {
            let cells = row(5 + i, title);
            hand(ui, p(205., y(5 + i)), cards);
            for (at, m) in cells.into_iter().zip(&self.models) {
                line(ui, at, format!("{}%", fold_rates(m.pattern)[i]), 16., TEXT);
            }
        }
        let top = y(6) + 34.;
        let say = |y, text: &str| line(ui, p(0., top + y), text, 16., TEXT);
        say(0., "A folded king of clubs rules out the top-pair bet.");
        say(23., "A folded jack of diamonds rules out the draw bet.");
        say(
            46.,
            "More club folds mean more draws. Your queens lead those.",
        );
        let m = &self.models[0];
        let equity = m.checkdown_equity * 100.;
        let bet = m.bet_probability * 100.;
        let both = format!(
            "Both cases    ·    {equity:.2}% checkdown equity    ·    Button bets {bet:.0}%"
        );
        line(ui, p(0., top + 76.), both, 15., BLUE);
        line(
            ui,
            p(0., top + 99.),
            "These replies apply only to the fixed ranges and actions here.",
            15.,
            MUTED,
        );
    }
}
