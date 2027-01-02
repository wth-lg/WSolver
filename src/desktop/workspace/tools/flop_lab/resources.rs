use super::*;
use crate::desktop::paint::right;

pub(super) fn fits(d: &FlopStudy, plan: &Prepared) -> bool {
    plan.budget().training_bytes(d.precision()) <= d.memory_mib << 20
}
pub(super) fn precision(d: &FlopStudy) -> &'static str {
    d.precision().label()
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
pub(super) fn show(ui: &mut Ui, a: Rect, d: &mut FlopStudy, p: &mut Arc<Prepared>) -> bool {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let label_at = |ui: &mut Ui, y, text| label(ui, row(y, 23.).left_center(), text, 15., MUTED);
    heading(ui, row(0., 27.).left_center(), "Resources", 21., TEXT);
    let good = fits(d, p);
    let usage = format!(
        "{:.1} / {} MiB",
        p.budget().training_bytes(d.precision()) as f64 / 1048576.,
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
    let mut mode = d.precision();
    buttons(
        ui,
        row(72., 40.),
        &[
            (Precision::Compact, "Compact"),
            (Precision::Double, "Double"),
            (Precision::Small, "Small"),
        ],
        &mut mode,
    );
    d.set_precision(mode);
    label_at(ui, 126., "Training memory limit");
    let minimum = p.budget().training_bytes(d.precision()).div_ceil(1 << 20);
    if (1..=16384).contains(&minimum) {
        let action = row(118., 30.).with_min_x(a.right() - 161.);
        if button(
            ui,
            action,
            &format!("Use {minimum} MiB"),
            (minimum == d.memory_mib).then_some(MINT),
        ) || key(ui, Key::U)
        {
            d.memory_mib = minimum;
            ui.ctx()
                .request_discard("Set the minimum whole MiB allowance");
        }
    }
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
    let plan = p.budget();
    let mut storage = String::new();
    if plan.folds != 0 {
        let cost = |shared| plan.storage_in(shared, d.precision()).div_ceil(1 << 20);
        let direct = format!("Direct rows   ·   {} MiB", cost(false));
        let shared = format!("Shared weights   ·   {} MiB", cost(true));
        let mut selected = plan.indexed;
        buttons(
            ui,
            row(287., 37.),
            &[(false, direct.as_str()), (true, shared.as_str())],
            &mut selected,
        );
        if selected != plan.indexed
            && let Some(next) = Arc::get_mut(p)
        {
            next.share_weights(selected);
            d.shared_weights = Some(selected);
        }
        storage = format!(
            " {direct}. {shared}. Selected {}.",
            if p.budget().indexed {
                "shared weights"
            } else {
                "direct rows"
            }
        );
    }
    let note = if !good
        && !plan.indexed
        && plan.storage_in(true, d.precision()) <= d.memory_mib << 20
    {
        "Over your limit. Shared weights fit with exactly the same cards and ranges."
    } else if !good && plan.training_bytes(Precision::Small) <= d.memory_mib << 20 {
        "Small fits your limit. It also rounds current turn and river play. Prices still use double precision."
    } else if !good && minimum > 16384 {
        "This estimate exceeds the largest preset. Try compact history, fewer turns or a smaller bet menu."
    } else if !good {
        "Over your limit. Use the rounded estimate or choose a preset. Compact history needs less space. Allow extra room for the app and macOS."
    } else if mode == Precision::Small {
        "Small also rounds current turn and river play. Prices use double precision. It can be slower. Leave room for the app."
    } else if plan.folds != 0 {
        "Both use the same exact fold weights. Direct rows can be faster. The limit covers training arrays. Allow extra room for the app."
    } else {
        "Use sets the smallest whole MiB limit that fits. This limit applies to training. Leave extra room for the app and macOS."
    };
    paragraph(
        ui,
        if plan.folds == 0 {
            row(298., 105.)
        } else {
            row(333., 68.)
        },
        note,
        if good { MUTED } else { CORAL },
    );
    readout(ui, a, "resource choices", || {
        format!(
            "{usage}. {} history. {}.{storage} {note}",
            precision(d),
            workers(d)
        )
    });
    button(
        ui,
        a.with_min_y(a.bottom() - 44.),
        "Back to settings",
        Some(MINT),
    ) || key(ui, Key::Escape)
}
