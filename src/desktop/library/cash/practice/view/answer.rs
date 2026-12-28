//! Review the first answer using only the question retained by the drill.
use super::*;
use crate::desktop::model::class;
use chop_solver::cards::{rank, suit};

pub(super) fn show(ui: &Ui, r: Rect, i: usize, q: &Question, choice: usize) {
    let p = r.min;
    let h = &q.hand;
    let bet = q.item.pot / 2.;
    let title = format!("First answer   ·   Hand {} of 4", i + 1);
    let line = format!("{}, then bet half the pot ({bet} bb).", preflop(q));
    heading(ui, p + vec2(0., 80.), &title, 20., MINT);
    label(ui, p + vec2(287., 80.), &line, 16., TEXT);
    let felt = rect(p.x, p.y + 109., r.width(), 132.);
    ui.painter().rect_filled(felt, 12, rgb(18, 48, 52));
    for (x, name, row) in [
        (20., "Flop", q.board.as_slice()),
        (250., "Button · Your hand", h.cards.as_slice()),
    ] {
        heading(ui, felt.min + vec2(x, 22.), name, 15., MINT);
        cards(ui, felt.min + vec2(x, 41.), row, 55.);
    }
    let pot = format!("Pot now   {} bb", q.item.pot + bet);
    let cost = format!("{bet} bb to call");
    let loss = h.loss(choice);
    let played = ["You folded", "You called"][choice];
    let value = format!("{} bb EV loss", amount(loss));
    let color = if loss > CLOSE { GOLD } else { MINT };
    for (x, caption, main, col) in [
        (450., pot.as_str(), &cost, TEXT),
        (650., played, &value, color),
    ] {
        label(ui, felt.min + vec2(x, 44.), caption, 17., TEXT);
        heading(ui, felt.min + vec2(x, 84.), main, 22., col);
    }
    readout(
        ui,
        r.with_min_y(p.y + 54.).with_max_y(felt.bottom()),
        "first answer",
        || {
            format!(
                "{title}. {line} Flop {}. You are the button with {}. {pot}. {cost}. {played}. {value}.",
                card_names(&q.board),
                card_names(&h.cards)
            )
        },
    );

    let diff = h.ev[1] - h.ev[0];
    let verdict = if diff == 0. {
        "Both moves have the same expected value here.".to_owned()
    } else {
        let better = if diff > 0. { "Calling" } else { "Folding" };
        let close = if diff.abs() <= CLOSE {
            "Close decision. "
        } else {
            ""
        };
        format!(
            "{close}{better} earns {} bb more on average with your exact cards.",
            amount(diff.abs())
        )
    };
    heading(ui, p + vec2(0., 275.), &verdict, 20., TEXT);
    readout(
        ui,
        rect(p.x, p.y + 250., r.width(), 48.),
        "answer gap",
        || verdict.clone(),
    );

    let group = class(h.cell());
    let class_label = format!("{group} class");
    heading(ui, p + vec2(16., 323.), "Move", 15., MUTED);
    right(ui, p + vec2(325., 323.), "Your hand EV", 15., MUTED);
    let mixes = [
        (
            "Hand mix",
            Some([f64::from(h.frequency[0]), f64::from(h.frequency[1])]),
            MINT,
        ),
        (&class_label[..], q.class_mix, TEXT),
        ("Full range", q.range_mix, TEXT),
    ];
    for (j, (label, _, _)) in mixes.iter().enumerate() {
        right(
            ui,
            p + vec2(510. + 180. * j as f32, 323.),
            label,
            15.,
            MUTED,
        );
    }
    for (a, name) in MOVES.iter().enumerate() {
        let row = rect(p.x, p.y + 344. + 61. * a as f32, r.width(), 55.);
        ui.painter().rect_filled(row, 9, WELL);
        let at = |x| row.left_center() + vec2(x, 0.);
        heading(ui, at(16.), name, 18., TEXT);
        if a == choice {
            heading(ui, at(86.), "Your move", 14., color);
        }
        let ev = format!("{} bb", amount(h.ev[a]));
        right(ui, at(325.), &ev, 18., TEXT);
        let mut description = format!("{name}. Exact hand EV {ev}.");
        for (j, (label, mix, col)) in mixes.iter().enumerate() {
            let x = 510. + 180. * j as f32;
            let value = if let Some(freq) = mix {
                let bar = rect(row.left() + x - 148., row.center().y - 3., 68., 6.);
                ui.painter().rect_filled(bar, 3, LINE);
                if freq[a] > 0. {
                    ui.painter().rect_filled(
                        bar.with_max_x(bar.left() + bar.width() * freq[a] as f32),
                        3,
                        *col,
                    );
                }
                frequency(freq[a])
            } else {
                "Unavailable".into()
            };
            right(ui, at(x), &value, 17., *col);
            description += &format!(" {label} {value}.");
        }
        readout(ui, row, ("answer values", a), || description.clone());
    }

    let share = 100. * h.deal_share;
    let share = if share < 0.0001 {
        format!("{share:.2e}%")
    } else {
        format!("{share:.4}%")
    };
    let [a, b] = h.cards;
    let kind = if rank(a) == rank(b) {
        "pairs of this rank"
    } else if suit(a) == suit(b) {
        "suited hands with these ranks"
    } else {
        "offsuit hands with these ranks"
    };
    let context = format!(
        "Your exact cards make up {share} of button hands facing this bet. {group} includes all {kind}. Both the class and the full range give more weight to hands that face this bet more often."
    );
    let detail = "Mix shows how often the model plays each move. EV is the average gain after costs and later play.";
    let gap = format!(
        "Saved strategy   ·   Whole-game gap {:.4}% of the starting pot",
        q.item.gap_pct
    );
    label(ui, p + vec2(0., 487.), detail, 16., TEXT);
    paragraph(ui, rect(p.x, p.y + 512., r.width(), 48.), &context, MUTED);
    label(ui, p + vec2(0., 580.), &gap, 14., MUTED);
    readout(ui, r.with_min_y(p.y + 465.), "answer context", || {
        format!("{detail} {context} {gap}")
    });
}
