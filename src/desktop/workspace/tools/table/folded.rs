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

pub(super) struct Lesson {
    models: [SixMax; 2],
    queens: [Card; 2],
    flop: [Card; 3],
    answers: [Option<Action>; 2],
    stage: Option<u64>,
}

pub(super) fn load(cancel: &AtomicBool) -> Result<Lesson, String> {
    let price = |pattern| cash::six_max(pattern, 1, cancel)?.ok_or("Stopped".to_owned());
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
        && ui.input(|i| {
            i.focused
                && !i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
        });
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

impl Lesson {
    fn spot(&self, ui: &Ui, r: Rect) {
        let at = |y| r.min + vec2(0., y);
        line(ui, at(12.), "You   ·   Big blind", 21., TEXT);
        let pot = self.models[0].committed.iter().sum::<u32>() as f64 / 2.;
        let bet = cash::BET as f64 / 2.;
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
        let pos = |y| felt.left_bottom() + vec2(0., y);
        line(
            ui,
            pos(29.),
            "Three folds. The button opens to 2.5 bb.",
            16.,
            TEXT,
        );
        line(ui, pos(54.), "The small blind folds. You call.", 16., TEXT);
        line(
            ui,
            pos(94.),
            format!("You check. The button bets {bet} bb."),
            19.,
            TEXT,
        );
        line(
            ui,
            pos(124.),
            format!(
                "Pot before the bet   {pot} bb     ·     Now   {} bb",
                pot + bet
            ),
            16.,
            MUTED,
        );
        line(
            ui,
            pos(166.),
            format!("Call {bet} bb to play for {final_pot} bb"),
            21.,
            MINT,
        );
        line(
            ui,
            pos(196.),
            format!(
                "Break even at {:.2}% equity   ·   No rake",
                100. * bet / final_pot
            ),
            16.,
            TEXT,
        );
        let low = |y| r.left_bottom() - vec2(0., y);
        line(
            ui,
            low(60.),
            "100 bb each   ·   Fixed example ranges",
            15.,
            BLUE,
        );
        line(
            ui,
            low(33.),
            "Preflop play and the flop bet are fixed. No raises.",
            15.,
            MUTED,
        );
        line(
            ui,
            low(11.),
            "After a call, the turn and river check through.",
            15.,
            MUTED,
        );
    }

    fn question(&self, ui: &Ui, r: Rect, index: usize) {
        let p = |x, y| r.min + vec2(x, y);
        line(
            ui,
            p(0., 12.),
            format!("Decision {} of 2   ·   Same cards and bet", index + 1),
            17.,
            BLUE,
        );
        line(ui, p(0., 58.), "Would you call with queens?", 27., TEXT);
        line(
            ui,
            p(0., 106.),
            "The first player folded before the flop. They start with",
            16.,
            TEXT,
        );
        line(
            ui,
            p(0., 129.),
            "either hand equally often. Only their fold rates change.",
            16.,
            TEXT,
        );
        for (i, cards) in [["Kc", "Jc"], ["Kd", "Jd"]].into_iter().enumerate() {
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
                format!("Folds {}%", if i == index { 80 } else { 20 }),
                18.,
                TEXT,
            );
        }
        let y = 226. + (r.height() - 462.) * 0.39;
        line(
            ui,
            p(0., y + 17.),
            "The button’s four starting hands",
            18.,
            TEXT,
        );
        line(ui, p(0., y + 54.), "Bets", 16., MUTED);
        hand(ui, p(102., y + 54.), ["Ah", "Kc"]);
        hand(ui, p(188., y + 54.), ["Jd", "Td"]);
        line(ui, p(0., y + 88.), "Checks", 16., MUTED);
        hand(ui, p(102., y + 88.), ["Ah", "Kd"]);
        hand(ui, p(188., y + 88.), ["Jc", "Tc"]);
    }

    fn compare(&self, ui: &Ui, r: Rect) {
        let p = |x, y| r.min + vec2(x, y);
        line(ui, p(0., 13.), "How the fold changes your call", 24., TEXT);
        let cols = [r.width() * 0.58, r.width() * 0.84];
        let y = |i: f32| 60. + i * (r.height() * 0.071).min(41.);
        for (i, title) in [
            "Folds 80% with",
            "Your choice",
            "Better move",
            "Equity vs bet",
            "Call minus fold",
            "Button bets Jd Td",
            "Button bets Ah Kc",
        ]
        .into_iter()
        .enumerate()
        {
            line(ui, p(0., y(i as f32)), title, 16., MUTED);
        }
        let name = |a| if a == Call { "Call" } else { "Fold" };
        for (i, &x) in cols.iter().enumerate() {
            let model = self.models[i];
            hand(
                ui,
                p(x + 22., y(0.)),
                if i == 0 { ["Kc", "Jc"] } else { ["Kd", "Jd"] },
            );
            line(ui, p(x, y(1.)), name(self.answers[i].unwrap()), 16., TEXT);
            line(ui, p(x, y(2.)), name(model.best_reply()), 18., MINT);
            line(
                ui,
                p(x, y(3.)),
                format!("{:.2}%", model.equity_facing_bet * 100.),
                17.,
                TEXT,
            );
            let delta = model.call_minus_fold() / 2.;
            line(
                ui,
                p(x, y(4.)),
                format!("{delta:+.3} bb"),
                17.,
                if delta > 0. { MINT } else { GOLD },
            );
            line(
                ui,
                p(x, y(5.)),
                if i == 0 { "80%" } else { "20%" },
                16.,
                TEXT,
            );
            line(
                ui,
                p(x, y(6.)),
                if i == 0 { "20%" } else { "80%" },
                16.,
                TEXT,
            );
        }
        let top = y(6.) + 38.;
        line(
            ui,
            p(0., top),
            "A folded Kc Jc blocks Ah Kc, leaving only Jd Td to bet.",
            16.,
            TEXT,
        );
        line(
            ui,
            p(0., top + 24.),
            "A folded Kd Jd blocks Jd Td, leaving only Ah Kc to bet.",
            16.,
            TEXT,
        );
        line(
            ui,
            p(0., top + 57.),
            format!(
                "Both bet {:.0}% of the time. Checkdown equity is {:.2}% in both.",
                100. * self.models[0].bet_probability,
                100. * self.models[0].checkdown_equity
            ),
            15.,
            BLUE,
        );
        line(
            ui,
            p(0., top + 82.),
            "These replies apply only to this fixed example.",
            15.,
            MUTED,
        );
    }
}
