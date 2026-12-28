use super::*;
use wsolver::play::retry::{Feedback, Method, Origin};

fn method(origin: &Origin) -> &'static str {
    let Origin::Practice { method, .. } = origin else {
        return "Native";
    };
    match method {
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
    }
}

fn amount(v: f32) -> String {
    if v == 0. {
        "0.000".into()
    } else if v.abs() < 0.000001 {
        format!("{v:.2e}")
    } else if v.abs() < 0.01 {
        format!("{v:.6}")
    } else {
        format!("{v:.3}")
    }
}

pub(super) fn show(
    ui: &Ui,
    q: &Question,
    r: Rect,
    f: Feedback<'_>,
    column: usize,
    focus: bool,
) -> bool {
    let diff = f.original.loss - f.selected.loss;
    let result = if diff > 0. {
        format!("Improved by {} bb", amount(diff))
    } else if diff < 0. {
        format!("Loss up by {} bb", amount(-diff))
    } else {
        "Same EV loss".into()
    };
    heading(
        ui,
        r.min + vec2(0., 18.),
        &result,
        22.,
        if diff > 0. { MINT } else { TEXT },
    );
    let again = button_response(
        ui,
        rect(r.right() - 122., r.top(), 122., 36.),
        "Try again",
        Some(MINT),
    );
    again.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Try again"));
    if focus {
        again.request_focus();
    }
    let mut summary = result;
    for (i, (who, col, loss)) in [
        ("Saved", f.original_column, f.original.loss),
        ("This try", column, f.selected.loss),
    ]
    .into_iter()
    .enumerate()
    {
        let y = r.top() + 61. + i as f32 * 28.;
        let move_name = choice(q, col);
        let mut loss_label = amount(loss);
        if diff != 0. && amount(f.original.loss) == amount(f.selected.loss) {
            loss_label = loss.to_string();
        }
        label(ui, pos2(r.left(), y), who, 15., MUTED);
        heading(ui, pos2(r.left() + 87., y), &move_name, 16., TEXT);
        right(
            ui,
            pos2(r.right(), y),
            format!("Loss  {loss_label} bb"),
            16.,
            TEXT,
        );
        summary.push_str(&format!(". {who} {move_name}, loss {loss_label} bb"));
    }
    let key = "retry result";
    readout(ui, r.with_max_y(r.top() + 103.), key, || {
        summary.replace(" bb", " big blinds")
    });
    ui.ctx()
        .accesskit_node_builder(ui.make_persistent_id(key), |n| {
            n.set_live(accesskit::Live::Polite)
        });
    let top = r.top() + 127.;
    let mix = r.right() - 142.;
    label(ui, pos2(r.left(), top), "Move", 14., MUTED);
    right(ui, pos2(mix, top), "Saved mix", 14., MUTED);
    right(ui, pos2(r.right(), top), "Net EV · bb", 14., MUTED);
    let step = ((r.height() - 248.) / f.prices.len() as f32).min(54.);
    for (i, p) in f.prices.iter().enumerate() {
        let y = top + 16. + (i as f32 + 0.5) * step;
        let row = rect(r.left(), y - step / 2., r.width(), step);
        ui.painter()
            .hline(row.x_range(), row.top(), Stroke::new(1., LINE));
        let text = choice(q, i);
        let mut ev = amount(p.ev);
        if f.prices
            .iter()
            .any(|other| other.ev != p.ev && amount(other.ev) == ev)
        {
            ev = p.ev.to_string();
        }
        if p.ev > 0. {
            ev.insert(0, '+');
        }
        let pct = match p.frequency {
            0. => "0%".into(),
            1. => "100%".into(),
            x if x < 0.001 => "<0.1%".into(),
            x if x > 0.999 => ">99.9%".into(),
            x => format!("{:.1}%", x * 100.),
        };
        label(ui, pos2(r.left(), y), &text, 15., TEXT);
        right(ui, pos2(mix, y), &pct, 15., TEXT);
        right(
            ui,
            pos2(r.right(), y),
            &ev,
            16.,
            if p.ev == f.selected.best_ev {
                MINT
            } else {
                TEXT
            },
        );
        readout(ui, row, ("saved price", i), || {
            format!("{text}. Saved mix {pct}. Net EV {ev} big blinds.")
                .replace(" bb", " big blinds")
        });
    }
    let gap = if f.gap_pct > 0. && f.gap_pct < 0.000001 {
        format!("{:.2e}", f.gap_pct)
    } else {
        format!("{:.6}", f.gap_pct)
    };
    let status = format!(
        "{}  ·  Gap {gap}% of pot  ·  Target {}%",
        method(&f.origin),
        display_chips(f.target_pct as f32)
    );
    let explain = "EV is the average net return from the start of the river. Loss is how far a move falls below the best EV for this hand.";
    let note = r.with_min_y(r.bottom() - 87.);
    label(ui, note.min + vec2(0., 10.), &status, 14., MINT);
    paragraph(ui, note.with_min_y(note.top() + 30.), explain, MUTED);
    readout(ui, note, "saved method", || format!("{status}. {explain}"));
    !focus && again.clicked() && !repeating(ui)
}
