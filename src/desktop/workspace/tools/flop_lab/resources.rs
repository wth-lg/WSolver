use super::*;
use crate::desktop::paint::right;

pub(super) fn fits(d: &FlopStudy, plan: &Prepared) -> bool {
    plan.bytes(d.compact) <= d.memory_mib << 20
}
pub(super) fn precision(d: &FlopStudy) -> &'static str {
    if d.compact { "Compact" } else { "Double" }
}
pub(super) fn workers(d: &FlopStudy) -> String {
    format!(
        "{} worker{}",
        d.workers,
        if d.workers == 1 { "" } else { "s" }
    )
}
pub(super) fn buttons<T: Copy + PartialEq>(
    ui: &mut Ui,
    r: Rect,
    choices: &[(T, &str)],
    selected: &mut T,
) {
    let width = (r.width() + 6.) / choices.len() as f32;
    for (i, &(value, name)) in choices.iter().enumerate() {
        let b = rect(r.left() + width * i as f32, r.top(), width - 6., r.height());
        if button(ui, b, name, (*selected == value).then_some(MINT)) {
            *selected = value;
            ui.ctx().request_discard("Update allowance");
        }
    }
}
pub(super) fn show(ui: &mut Ui, a: Rect, d: &mut FlopStudy, p: &Prepared) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let label_at = |ui: &mut Ui, y, text| label(ui, row(y, 23.).left_center(), text, 15., MUTED);
    heading(ui, row(0., 27.).left_center(), "Resources", 21., TEXT);
    let good = fits(d, p);
    let usage = format!(
        "{:.1} / {} MiB",
        p.bytes(d.compact) as f64 / 1048576.,
        d.memory_mib
    );
    right(
        ui,
        row(0., 27.).right_center(),
        &usage,
        16.,
        if good { MINT } else { CORAL },
    );
    label_at(ui, 43., "Training history");
    buttons(
        ui,
        row(72., 40.),
        &[(true, "Compact"), (false, "Double")],
        &mut d.compact,
    );
    label_at(ui, 126., "Training memory limit");
    buttons(
        ui,
        row(154., 40.),
        &[
            (1024, "1 GiB"),
            (2048, "2 GiB"),
            (4096, "4 GiB"),
            (8192, "8 GiB"),
            (16384, "16 GiB"),
        ],
        &mut d.memory_mib,
    );
    label_at(ui, 208., "Solver workers");
    buttons(
        ui,
        row(236., 40.),
        &[
            (1, "1"),
            (2, "2"),
            (4, "4"),
            (6, "6"),
            (8, "8"),
            (12, "12"),
            (16, "16"),
        ],
        &mut d.workers,
    );
    let note = if !good {
        "Over your limit. Choose a larger allowance or compact history. Keep enough memory free for the app and macOS."
    } else {
        "Use fewer workers to leave your Mac responsive. Compact saves space on past rounds. Final prices always use double precision. Allow extra memory for the app."
    };
    paragraph(ui, row(298., 105.), note, if good { MUTED } else { CORAL });
    readout(ui, a, "resource choices", || {
        format!("{usage}. {} history. {}. {note}", precision(d), workers(d))
    });
    button(
        ui,
        a.with_min_y(a.bottom() - 44.),
        "Back to settings",
        Some(MINT),
    ) || key(ui, Key::Escape)
}
