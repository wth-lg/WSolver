use super::super::{
    amount,
    result::{percent, price},
    seat, title,
};
use super::{Answer, Question, Spot, key};
use crate::desktop::{model::class, paint::*};
use chop_solver::equity::combo_cards;
use eframe::egui::*;
use wsolver::table::{Action, external::Signal};

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    spot: &Spot,
    a: &Answer,
    q: &mut Question,
    last: bool,
) -> bool {
    let h = q.class;
    let cards = combo_cards(a.check.chart.hands[h].representative as usize);
    let d = &a.decision;
    let p = spot.pos();
    let who = seat(spot.game.stacks.len(), d.actor);
    let posted = p.bets()[d.actor] + spot.game.ante;
    let action = |i: usize| {
        let m = d.actions[i];
        title(
            m,
            p.play(d.actor, m).unwrap().bets()[d.actor] - p.bets()[d.actor],
        )
    };
    let loc = |y| r.min + vec2(0., y);
    let line = |y, h| rect(r.left(), r.top() + y, r.width(), h);
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(r.left() + 56. * i as f32, r.top(), 50., 70.), c);
    }
    let name = format!("{}   ·   {who}", class(h));
    let chips = format!(
        "{} bb paid   ·   {} bb left",
        amount(posted),
        amount(spot.game.stacks[d.actor] - posted)
    );
    heading(ui, loc(19.) + vec2(122., 0.), &name, 18., TEXT);
    label(ui, loc(49.) + vec2(122., 0.), &chips, 14., MUTED);
    readout(ui, line(0., 76.), "your preflop cards", || {
        format!("{name}. {}. {chips}.", card_names(&cards))
    });
    let Some(chosen) = q.chosen else {
        let ask = "What would you do?";
        heading(ui, loc(106.), ask, 21., TEXT);
        readout(ui, line(85., 39.), "your preflop move", || ask.into());
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
        ];
        let step = ((r.height() - 206.) / d.actions.len() as f32).min(70.);
        for (i, &m) in d.actions.iter().enumerate() {
            let bar = line(136. + i as f32 * step, step - 6.);
            let col = match m {
                Action::Call | Action::Check => Some(MINT),
                Action::Fold => None,
                _ => Some(GOLD),
            };
            label(ui, bar.left_center(), i + 1, 15., MUTED);
            if button(ui, bar.with_min_x(r.left() + 25.), &action(i), col) || key(ui, keys[i]) {
                q.chosen = Some(i);
                ui.ctx().request_discard("Check the practice choice");
                return false;
            }
        }
        let (n, weight) = a.check.chart.practice_coverage();
        let hint = format!(
            "Drawn from {n} hands that cover {} of this range. Pick a move or press its number.",
            percent(if n == 169 { 1. } else { weight })
        );
        let foot = line(r.height() - 62., 62.);
        paragraph(ui, foot, &hint, MUTED);
        readout(ui, foot, "practice coverage", || hint.clone());
        return false;
    };
    let review = q.check.review(chosen).unwrap();
    let (title, col, why) = match review.signal {
        Signal::Ahead => (
            "Ahead on both checks",
            MINT,
            "Your move led every other move on both checks. The table compares it with the closest alternative.",
        ),
        Signal::Behind => (
            "Try another move",
            GOLD,
            "The alternative earned more on both checks. A negative difference means your move earned less.",
        ),
        Signal::Close => (
            "Too close to call",
            BLUE,
            "The checks disagreed or the difference was small compared with deal noise. Either move is worth reviewing.",
        ),
        Signal::Limited => ("Limited evidence", GOLD, q.check.caution().unwrap()),
    };
    let mix = d.classes[h].strategy().unwrap();
    let picked = format!(
        "You chose {}   ·   Solver {}",
        action(chosen),
        percent(mix[chosen])
    );
    let opponent = format!(
        "Compared with {}   ·   Solver {}",
        action(review.other),
        percent(mix[review.other])
    );
    heading(ui, loc(101.), title, 21., col);
    label(ui, loc(137.), &picked, 15., TEXT);
    label(ui, loc(163.), &opponent, 15., MUTED);
    paragraph(ui, line(187., 78.), why, TEXT);
    let mut detail = format!("{title}. {picked}. {opponent}. {why}");
    for (i, v) in review.gaps.iter().enumerate() {
        let text = format!(
            "Check {}   ·   {} bb   ·   Error {:.4} bb",
            i + 1,
            price(v.mean / 2.),
            v.error / 2.
        );
        let bar = line(271. + i as f32 * 41., 36.);
        ui.painter().rect_filled(bar, 7, WELL);
        label(ui, bar.left_center() + vec2(12., 0.), &text, 15., TEXT);
        detail += &format!(" {text}.");
    }
    let hint = if r.height() > 520. {
        "32,768 deals per check. The error measures the effect of random deals. Training the players again can also change these results. To count as ahead, your move must beat each other move by more than twice the error on both checks."
    } else {
        "32,768 deals per check. Error covers the deals only."
    };
    paragraph(ui, line(358., r.height() - 409.), hint, MUTED);
    readout(ui, line(83., r.height() - 135.), "preflop feedback", || {
        format!("{detail} {hint}")
    });
    button(
        ui,
        r.with_min_y(r.bottom() - 42.),
        if last { "Finish" } else { "Next hand" },
        Some(MINT),
    ) || key(ui, Key::N)
}
