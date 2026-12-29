//! Quote the same one-shot Compact solve the experiment would run.
use super::*;
use crate::desktop::model::Limits;
use wsolver::postflop::{ChanceWork, CompactEstimate, Preflight, sharing::Mode};

const MIB: usize = 1 << 20;

// Keep an increase on the single task that received consent. No editor preference.
pub(super) enum Limit {
    Study,
    Once(usize),
}

impl Limit {
    fn for_quote(q: &CompactEstimate) -> Option<Self> {
        if q.fits_with_reports() {
            return Some(Self::Study);
        }
        let mib = q.with_reports_bytes.div_ceil(MIB);
        (mib <= Limits::COMPACT_MIB as usize).then_some(Self::Once(mib))
    }

    pub(super) fn button(ui: &Ui, run: Rect, editor: &Editor, title: &str) -> Option<Self> {
        if let Phase::Estimate(q) = &editor.phase {
            match Self::for_quote(q) {
                Some(Self::Once(mib)) => {
                    return control(
                        ui,
                        run,
                        &format!("Solve once · {mib} MiB"),
                        Some(GOLD),
                        editor.scale(),
                    )
                    .then_some(Self::Once(mib));
                }
                None => {
                    note(
                        ui,
                        run,
                        "Edit the rules to fit.",
                        15. * editor.scale(),
                        GOLD,
                    );
                    return None;
                }
                Some(Self::Study) => {}
            }
        }
        control(
            ui,
            run,
            title,
            (editor.tab == Tab::Pins).then_some(MINT),
            editor.scale(),
        )
        .then_some(Self::Study)
    }
}

pub(super) fn available(study: &Study) -> bool {
    study.board.len() < 5 && matches!(study.solved.method(), Method::Compact(_))
}

pub(super) fn check(solved: &Solved, locks: Vec<Lock>, stop: &AtomicBool) -> Result<Phase, String> {
    let Method::Compact(info) = solved.method() else {
        return Err("Choose a Compact study.".into());
    };
    let mut spot = solved.tree().spot().clone();
    spot.locks.extend(locks);
    let quote = Preflight::new(spot, info.requested, stop)?.estimate(info.schedule)?;
    Ok(Phase::Estimate(Box::new(quote)))
}

pub(super) fn offer(ui: &Ui, area: Rect, phase: &Phase, busy: bool, scale: f32) -> bool {
    let text = match phase {
        Phase::Estimate(_) => "Memory checked. No solve started.",
        Phase::Ready(_) => "Compare the two results on the right.",
        _ if busy => return false,
        _ => return control(ui, area, "Check memory", None, scale),
    };
    note(ui, area.shrink2(vec2(0., 5.)), text, 14. * scale, MUTED);
    false
}

pub(super) fn show(ui: &Ui, r: Rect, study: &Study, q: &CompactEstimate, scale: f32) -> bool {
    let Method::Compact(original) = study.solved.method() else {
        return true;
    };
    let x = r.left();
    let y = r.top();
    let w = r.width();
    heading(ui, pos2(x, y + 17.), "Solver memory", 20. * scale, TEXT);
    let back = control(
        ui,
        rect(r.right() - 168., y, 168., 36.),
        "Back to hands",
        None,
        scale,
    );
    let fits = q.fits_with_reports();
    let tint = if fits { MINT } else { GOLD };
    let panel = rect(x, y + 52., w, 222.);
    ui.painter().rect_filled(panel, 14, WELL);
    let title = if fits {
        format!("Fits the {} MiB limit", q.limit_bytes / MIB)
    } else {
        format!("Needs {} MiB", q.with_reports_bytes.div_ceil(MIB))
    };
    let charge = if fits {
        "With results".to_string()
    } else {
        format!("{} MiB limit", q.limit_bytes / MIB)
    };
    heading(ui, pos2(x + 20., y + 88.), &title, 22. * scale, tint);
    right(
        ui,
        pos2(r.right() - 20., y + 88.),
        &charge,
        15. * scale,
        MUTED,
    );
    readout(ui, rect(x, y + 52., w, 62.), "estimate", || {
        format!("Solver memory. {title}. {charge}.")
    });
    let largest = original.estimated_bytes.max(q.with_reports_bytes).max(1);
    let row = |r: Rect, title: &str, bytes: usize, mode: Mode, color: Color32| {
        let kind = if mode == Mode::Suits {
            "Shared suits"
        } else {
            "Separate suits"
        };
        let size = format!("{:.2} MiB", bytes as f64 / MIB as f64);
        let y = r.top() + 14.;
        heading(ui, pos2(r.left(), y), title, 16. * scale, TEXT);
        label(ui, pos2(r.left() + 161., y), kind, 15. * scale, MUTED);
        right(ui, pos2(r.right(), y), &size, 17. * scale, color);
        let bar = rect(r.left(), r.top() + 37., r.width(), 9.);
        ui.painter().rect_filled(bar, 5, LINE);
        ui.painter().rect_filled(
            bar.with_max_x(r.left() + r.width() * bytes as f32 / largest as f32),
            5,
            color,
        );
        readout(ui, r, title, || {
            format!("{title}, {size}, {kind}, {bytes} bytes.")
        });
    };
    let bar = |top| rect(x + 20., y + top, w - 40., 52.);
    row(
        bar(121.),
        "Original",
        original.estimated_bytes,
        original.storage,
        MUTED,
    );
    row(
        bar(193.),
        "With rules",
        q.with_reports_bytes,
        q.storage,
        tint,
    );

    let explain = match q.chance {
        ChanceWork::Runouts {
            cards_per_branch, ..
        } if q.storage == Mode::Suits => {
            let street = if study.board.len() == 3 {
                "turn"
            } else {
                "river"
            };
            let count = 52 - study.board.len();
            let intro = if q.payload_bytes > original.payload_bytes {
                "Fewer suits match under these rules."
            } else {
                "Matching suits share work."
            };
            format!(
                "{intro} The solver groups {count} possible {street} cards into {cards_per_branch} cases. Every legal deal still counts."
            )
        }
        _ if q.requested == Mode::Physical => {
            "This study keeps suits separate by choice. Every legal deal still counts.".into()
        }
        _ if original.storage == Mode::Suits && q.storage == Mode::Physical => {
            "These rules make the suits play differently. The solver now stores them separately."
                .into()
        }
        _ if q.storage == Mode::Suits => {
            "Matching suits share work. Every legal deal still counts.".into()
        }
        _ => "The solver stores suits separately for this board, these ranges and these rules."
            .into(),
    };
    note(
        ui,
        rect(x + 6., y + 298., w - 12., 72.),
        &explain,
        16. * scale,
        TEXT,
    );
    let action = match Limit::for_quote(q) {
        Some(Limit::Study) => {
            "Ready to solve. You can still edit the rules or go back to compare hands.".to_owned()
        }
        Some(Limit::Once(mib)) => format!(
            "Solve once raises the limit to {mib} MiB for this run only. Study keeps its {} MiB limit.",
            q.limit_bytes / MIB
        ),
        None => format!(
            "This exceeds the {} MiB maximum. Change the rules or start a smaller study.",
            Limits::COMPACT_MIB
        ),
    };
    note(
        ui,
        rect(x + 6., y + 376., w - 12., 78.),
        &action,
        16. * scale,
        tint,
    );
    note(
        ui,
        rect(x + 6., r.bottom() - 66., w - 12., 66.),
        "Estimates cover one solve and its results. The app and other processes need extra RAM.",
        14. * scale,
        MUTED,
    );
    back
}
