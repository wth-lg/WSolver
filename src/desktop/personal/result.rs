use super::*;
use wsolver::play::retry::{
    Method,
    drill::{Feedback, Support},
};
pub(super) fn amount(n: f64) -> String {
    if n == 0. {
        "0".into()
    } else if n.abs() < 0.000001 {
        format!("{n:.3e}")
    } else if n.abs() < 0.01 {
        format!("{n:.6}")
    } else {
        format!("{n:.3}")
    }
}

pub(super) fn show(ui: &Ui, r: Rect, q: &Question, column: usize, f: Feedback<'_>) {
    let p = r.min;
    let g = f.selected;
    text(
        ui,
        p + vec2(0., 15.),
        format!("EV loss   {} bb", amount(g.loss.into())),
        24.,
        if g.loss > 0.01 { GOLD } else { MINT },
    );
    text(
        ui,
        p + vec2(0., 53.),
        format!(
            "Your EV   {} bb     ·     Best EV   {} bb",
            amount(g.chosen_ev.into()),
            amount(g.best_ev.into())
        ),
        16.,
        TEXT,
    );
    let m = f.model;
    let x = r.width();
    label(ui, p + vec2(0., 88.), "Action", 14., MUTED);
    right(ui, p + vec2(x - 126., 88.), "Saved mix", 14., MUTED);
    right(ui, p + vec2(x, 88.), "EV (bb)", 14., MUTED);
    let row = ((r.height() - 267.) / m.prices.len() as f32).min(38.);
    for (i, price) in m.prices.iter().enumerate() {
        let y = p.y + 98. + (i as f32 + 0.5) * row;
        let name = play::choice(q, i);
        let mix = match price.frequency {
            0. => "0%".into(),
            1. => "100%".into(),
            v if v < 0.001 => "<0.1%".into(),
            v if v > 0.999 => ">99.9%".into(),
            v => format!("{:.1}%", 100. * v),
        };
        let ev = amount(price.ev.into());
        if i == column {
            ui.painter().rect_filled(
                rect(p.x - 6., y - row / 2. + 1., x + 12., row - 2.),
                6,
                WELL,
            );
            right(ui, pos2(p.x + x - 214., y), "You", 14., GOLD);
        }
        label(ui, pos2(p.x, y), &name, 15., TEXT);
        right(ui, pos2(r.right() - 126., y), &mix, 15., TEXT);
        right(
            ui,
            pos2(r.right(), y),
            &ev,
            16.,
            if price.ev == g.best_ev { MINT } else { TEXT },
        );
        readout(ui, rect(p.x, y - row / 2., x, row), ("result", i), || {
            format!(
                "{} {name}. Mix {mix}. EV {ev} big blinds.",
                if i == column { "Your move" } else { "" }
            )
        });
    }
    let method = match m.method {
        Method::Native if matches!(m.support,Support::Study(s) if s.native_i16) => "Native i16",
        Method::Native => "Native",
        Method::Stock => "Compact Stock",
        Method::CfrPlus => "Compact CFR+",
        Method::DcfrPlus => "Compact DCFR+",
        Method::Dcfr => "Compact DCFR",
        Method::Hs15 => "Compact HS-15",
        Method::Hs30 => "Compact HS-30",
        Method::PcfrPlus => "Compact PCFR+",
        Method::PdcfrPlus => "Compact PDCFR+",
        Method::Half => "Compact Half",
    };
    let note = r.bottom() - 140.;
    if let Some((_, original)) = f.original {
        text(
            ui,
            pos2(p.x, note - 24.),
            format!("Original loss   {} bb", amount(original.loss.into())),
            14.,
            MUTED,
        );
    }
    text(
        ui,
        pos2(p.x, note),
        format!(
            "{method}   ·   Gap {}% of pot   ·   Target {}%",
            amount(m.gap_pct),
            chips(m.target_pct as f32)
        ),
        14.,
        MINT,
    );
    let explanation = "EV is the average net return from the river start. Loss compares your move with the best EV before rounding.";
    let area = rect(p.x, note + 18., x, 66.);
    paragraph(ui, area, explanation, MUTED);
    readout(ui, area, "EV note", || explanation.into());
}
