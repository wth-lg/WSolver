use super::{Assessment, Practice, review, verb};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::features::describe;
use wsolver::table::sampled::six::flop::Grade;

pub(super) fn hand(h: &Practice) -> &'static str {
    let pair = h.cards(h.hero()).unwrap();
    describe(h.board(), pair).unwrap().label()
}

pub(super) fn show(ui: &Ui, side: Rect, h: &Practice, m: &Assessment, method: &str) -> bool {
    panel(ui, side);
    let b = side.shrink(20.);
    let top = |y| b.min + vec2(0., y);
    let grade = m.grade();
    let (summary, ink, reason) = review::verdict(grade);
    let yours = verb(m.chosen);
    let other = verb(m.other);
    let made = hand(h);
    let lead = format!("{made}   ·   You chose {yours}");
    label(ui, top(12.), &lead, 15., MUTED);
    heading(ui, top(49.), summary, 25., ink);

    let frame = Rect::from_min_size(top(82.), vec2(b.width(), 98.));
    ui.painter().rect_filled(frame, 11, WELL);
    let mut words = format!("{lead}. {summary}. ");
    let lesson = if let (Some(ticks), Some(share)) = (m.loss_ticks(), m.loss_percent_of_pot()) {
        let cost = if ticks == 0. {
            "0 bb".to_owned()
        } else if ticks < 0.02 {
            "<0.01 bb".into()
        } else {
            format!("{:.2} bb", ticks / 2.)
        };
        let part = if share > 0. && share < 0.1 {
            "<0.1% of pot".to_owned()
        } else {
            format!("{share:.1}% of pot")
        };
        label(ui, top(107.) + vec2(15., 0.), "Estimated cost", 14., MUTED);
        heading(ui, top(145.) + vec2(15., 0.), &cost, 27., ink);
        right(ui, frame.right_bottom() - vec2(16., 35.), &part, 17., TEXT);
        words.push_str(&format!("Estimated cost {cost}. {part}. "));
        if grade == Grade::Ahead {
            format!(
                "{yours} earned more than {other} on both sets of fresh deals. A good choice can still lose this hand."
            )
        } else {
            format!(
                "{other} earned more on both sets of fresh deals. The cost is the average amount you gave up by choosing {yours}."
            )
        }
    } else {
        heading(ui, top(109.) + vec2(15., 0.), "Cost unavailable", 19., ink);
        paragraph(
            ui,
            frame.shrink(15.).with_min_y(top(131.).y),
            "The estimates need stronger evidence before we score this move.",
            MUTED,
        );
        words.push_str("Cost unavailable. ");
        reason.to_owned()
    };
    paragraph(ui, b.with_min_y(top(199.).y), &lesson, TEXT);
    let y = (b.height() - 157.).max(292.);
    words.push_str(&lesson);
    if let Some(chosen) = m.frequency.filter(|_| m.training >= 100) {
        let played = format!("{method} with this hand");
        let freq = |v: f64| {
            if v > 0. && v < 0.001 {
                "<0.1%".into()
            } else if v < 1. && v > 0.999 {
                ">99.9%".into()
            } else {
                format!("{:.1}%", v * 100.)
            }
        };
        let left = h.node().choices().next().unwrap().0;
        let (first, second, p) = if left == m.chosen {
            (yours, other, chosen)
        } else {
            (other, yours, 1. - chosen)
        };
        let a = format!("{first}  {}", freq(p));
        let z = format!("{second}  {}", freq(1. - p));
        label(ui, top(y), &played, 14., MUTED);
        heading(ui, top(y + 30.), &a, 16., BLUE);
        right(ui, top(y + 30.) + vec2(b.width(), 0.), &z, 16., MINT);
        let track = Rect::from_min_size(top(y + 49.), vec2(b.width(), 10.));
        ui.painter().rect_filled(track, 4, MINT);
        ui.painter().rect_filled(
            track.with_max_x(track.left() + track.width() * p as f32),
            4,
            BLUE,
        );
        words.push_str(&format!(" {played}. {a}. {z}."));
    }
    let note = if h.board().len() == 5 {
        "Press E to inspect both estimates."
    } else {
        "Estimates assume no later bets. E shows both samples."
    };
    let btn = rect(b.right() - 141., b.bottom() - 50., 141., 50.);
    paragraph(
        ui,
        b.with_min_y(btn.top() - 6.).with_max_x(btn.left() - 17.),
        note,
        MUTED,
    );
    readout(ui, b.with_max_y(btn.top() - 7.), "decision lesson", || {
        format!("{words} {note} Play it out to follow the actual deal.")
    });
    button(ui, btn, "Play it out", Some(MINT)) || super::key(ui, Key::Enter)
}
