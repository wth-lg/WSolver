//! Compare the original grid on two samples before interpreting extra training.
use super::super::signed;
use super::{Action, Comparison, bb};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::sampled::six::Chart;

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    c: &Comparison,
    quick: &Chart,
    hand: usize,
    action: usize,
    base: usize,
) {
    let at = |y| r.min + vec2(9., y);
    let end = |x, y| pos2(r.left() + r.width() * x - 10., r.top() + y);
    let name = |a| match a {
        Action::Fold => "folding".to_owned(),
        Action::Check => "checking".to_owned(),
        Action::Call => "calling".to_owned(),
        Action::RaiseTo(t) => format!("raising to {} bb", bb(t)),
    };
    let pair = format!(
        "Positive favors {} over {}.",
        name(quick.actions[action]),
        name(quick.actions[base])
    );
    heading(ui, at(10.), "Sample", 14., MUTED);
    for (x, label) in [(0.54, "Gap bb"), (0.73, "SE"), (1., "Effective")] {
        right(ui, end(x, 10.), label, 14., MUTED);
    }
    let mut spoken = String::new();
    let mut signs = [0; 3];
    let mut sparse = false;
    let mut unknown = false;
    let mut close = false;
    let mut fallback = false;
    for (i, (tag, chart)) in [
        ("Compare EV", quick),
        ("Original", &c.original),
        ("Trained here", &c.retrained),
    ]
    .into_iter()
    .enumerate()
    {
        let top = 27. + i as f32 * 40.;
        let tile = rect(r.left(), r.top() + top, r.width(), 35.);
        ui.painter().rect_filled(tile, 7, WELL);
        let mid = top + 17.5;
        heading(ui, at(mid), tag, 15., if i == 0 { BLUE } else { TEXT });
        let mut gap = "—".to_owned();
        let mut se = gap.clone();
        let mut count = gap.clone();
        if let Some(v) = &chart.classes[hand].conditional
            && let Some(d) = v.difference(action, base)
        {
            gap = signed(d.ticks);
            if d.ticks.abs() >= 0.001 {
                signs[i] = if d.ticks > 0. { 1 } else { -1 };
            }
            count = format!("{:.0}", v.effective_samples);
            sparse |= v.effective_samples < 100.;
            fallback |= v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0;
            if let Some(s) = d.standard_error {
                se = format!("{:.3}", s * 0.5);
                close |= d.ticks.abs() <= 2. * s;
            } else {
                unknown = true;
            }
        } else {
            unknown = true;
        }
        right(ui, end(0.54, mid), &gap, 15., TEXT);
        right(ui, end(0.73, mid), &se, 15., MUTED);
        right(ui, end(1., mid), &count, 15., MUTED);
        spoken += &format!("{tag}. Gap {gap} bb, standard error {se}, {count} effective deals. ");
    }
    let title = if unknown {
        "A gap or its error is missing."
    } else if signs[0] * signs[1] < 0 {
        "The order flipped on fresh deals."
    } else if signs[1] * signs[2] < 0 {
        "The order flipped after training."
    } else {
        "What changed between rows?"
    };
    let why = "Compare EV and Original use the same strategy on different cards. Original and Trained here use the same cards with different strategies.";
    let note = if unknown {
        "A dash means there is no estimate. Try a different hand."
    } else if fallback {
        "Some moves were untrained. Treat the gaps with caution."
    } else if sparse {
        "Fewer than 100 effective deals in at least one row. The ranking can change."
    } else if close {
        "At least one gap is within two standard errors of zero. Its sign can change with the sample."
    } else {
        "SE measures sampling error for each gap. It excludes training noise and does not test differences between rows."
    };
    label(ui, at(162.), &pair, 14., TEXT);
    heading(ui, at(196.), title, 17., MINT);
    paragraph(ui, r.shrink(9.).with_min_y(at(213.).y), why, TEXT);
    paragraph(
        ui,
        r.shrink(9.).with_min_y(at(268.).y),
        note,
        if unknown || fallback || sparse || close {
            GOLD
        } else {
            MUTED
        },
    );
    readout(ui, r, "estimate samples", || {
        format!("{pair} {spoken}{title} {why} {note}")
    });
}
