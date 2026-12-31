//! Keep each measured change signed, including when it loses on
//! unseen deals. Reporting a floor of zero would bias this check.
use super::*;

pub(super) fn show(ui: &Ui, b: Rect, r: &Checkup, seats: usize) {
    let title = format!(
        "Sampled gains in bb    ·    {seats} dealt in    ·    {} draws per player in each set",
        r.draws
    );
    heading(ui, b.min + vec2(0., 11.), &title, 17., MINT);
    let heads = [
        "Found in search",
        "On new deals",
        "Standard error",
        "Effective draws",
    ];
    let xs = [0.40, 0.596, 0.797, 0.985].map(|f| b.left() + b.width() * f);
    label(ui, b.min + vec2(13., 55.), "Player", 14., MUTED);
    for (&x, h) in xs.iter().zip(heads) {
        right(ui, pos2(x, b.top() + 55.), h, 14., MUTED);
    }
    let dy = ((b.height() - 192.) / r.changes.len() as f32).clamp(21., 52.);
    for (i, d) in r.changes.iter().enumerate() {
        let row = rect(b.left(), b.top() + 73. + dy * i as f32, b.width(), dy - 2.);
        if i % 2 == 0 {
            ui.painter().rect_filled(row, 5, WELL);
        }
        let y = row.center().y;
        let name = seat(seats, d.seat);
        let found = format!("{:+.4}", d.selected / 2.);
        let measured = format!("{:+.4}", d.measured.ticks / 2.);
        let err = d
            .measured
            .error
            .map_or("Unknown".into(), |x| format!("{:.4}", x / 2.));
        let samples = format!("{:.1}", d.effective);
        label(ui, pos2(row.left() + 13., y), name, 14., TEXT);
        let close = d.effective < 32.
            || d.measured
                .error
                .is_none_or(|e| d.measured.ticks.abs() <= 2. * e);
        for (j, value) in [&found, &measured, &err, &samples].into_iter().enumerate() {
            let color = if j != 1 {
                TEXT
            } else if close {
                GOLD
            } else {
                MINT
            };
            right(ui, pos2(xs[j], y), value, 15., color);
        }
        readout(ui, row, ("measured change", i), || {
            format!(
                "{name}. Search {found} bb. New deals {measured} bb. Standard error {err} bb. {samples} effective draws."
            )
        });
    }
    let note = b.with_min_y(b.top() + 82. + dy * r.changes.len() as f32);
    let what = "Each player tries a different strategy against fixed opponents. A change that helped in the search can lose on new deals. Gold marks results within two standard errors of zero or under 32 effective draws.";
    let why = "This check covers the selected changes only. It cannot prove an equilibrium.";
    paragraph(ui, note, what, TEXT);
    label(ui, note.min + vec2(0., 70.), why, 15., MUTED);
    readout(ui, note, "sampled scope", || {
        format!("{title}. {what} {why}")
    });
}
