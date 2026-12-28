use super::{Page, State};
use crate::desktop::{
    limits::memory,
    model::{Study, schedule_name},
    paint::*,
};
use eframe::egui::*;
use std::sync::{Arc, Weak};
use wsolver::{
    Stop,
    navigation::{CompactInfo, Method, Solved},
    postflop::sharing::Mode,
};

pub(super) fn show(ui: &Ui, area: Rect, page: Page, state: &State, notice: Option<&str>) {
    let (text, color) = match state {
        State::Ready(session) => return solved(ui, area, page, &session.study, notice),
        State::Running { .. } => ("Solving locally…", MINT),
        State::Failed(_) => ("Check setup", CORAL),
        State::Editing => ("Setup changed", MUTED),
    };
    if let Some(notice) = notice {
        label(ui, area.left_center(), notice, 13., MINT);
    }
    right(ui, area.right_center(), text, 14., color);
    readout(ui, area, "solve status", || {
        let status = if matches!(state, State::Failed(_)) {
            "Solve failed. Check setup."
        } else {
            text
        };
        match notice {
            Some(name) => format!("{name}. {status}"),
            None => status.into(),
        }
    });
}

// Keep a stable focus target for one visit without retaining the solver.
// An allocator may reuse the previous result's address on a fresh solve.
#[derive(Clone, Default)]
struct Visit {
    result: Weak<Solved>,
    first: u64,
    last: u64,
}

fn control(ui: &Ui, area: Rect, page: Page, study: &Study) -> Response {
    let key = ui.make_persistent_id(("solve details", page));
    let pass = ui.ctx().cumulative_pass_nr();
    let first = ui.data_mut(|data| {
        let visit = data.get_temp_mut_or_default::<Visit>(key);
        let result = Arc::downgrade(&study.solved);
        if !visit.result.ptr_eq(&result) || visit.last + 1 != pass {
            visit.first = pass;
            visit.result = result;
        }
        visit.last = pass;
        visit.first
    });
    hit(ui, area, key.with(first))
}

fn gap(value: f64, target: f32) -> String {
    if !value.is_finite() || value < 0. {
        "Gap unavailable".into()
    } else if value != 0. && !(0.0001..1000.).contains(&value) {
        format!("Gap {value:.2e}% pot")
    } else if value > 0. && (value < 0.001 || (value - f64::from(target)).abs() < 0.0005) {
        // Keep a close miss distinguishable from the target at normal display precision.
        format!("Gap {value:.6}% pot")
    } else {
        format!("Gap {:.3}% pot", value.abs())
    }
}

pub(super) fn solved(ui: &Ui, area: Rect, page: Page, study: &Study, notice: Option<&str>) {
    let (reason, color) = match study.stopped {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Iteration limit", GOLD),
        Stop::Deadline => ("Time limit", GOLD),
    };
    let method = match study.solved.method() {
        Method::Native => "Native".to_owned(),
        Method::Compact(_) if study.wide => "Wide · Session only".into(),
        Method::Compact(info) => format!("Compact · {}", schedule_name(info.schedule)),
    };
    let (outcome, tag) = if study.stopped == Stop::Target {
        (reason, method.as_str())
    } else {
        ("Target missed", reason)
    };
    let goal = study.solved.tree().spot().target_exploitability;
    let gap = gap(study.gap, goal);
    let b = control(ui, area, page, study);
    let p = ui.painter();
    if b.hovered() || b.has_focus() {
        p.rect_filled(area, 8, PANEL);
    }
    if b.has_focus() {
        outline(ui, area, 8, MINT);
    }
    let title = area.left_center() - vec2(0., 9.);
    let end = area.right_center() + vec2(0., if area.width() < 180. { -9. } else { 9. });
    p.circle_filled(title + vec2(11., 0.), 4., color);
    let tag_pos = pos2(area.right() - 7., title.y);
    if let Some(notice) = notice {
        right(ui, tag_pos, notice, 13., MINT);
    } else if area.width() >= 180.
        && (area.width() >= 224. || study.stopped != Stop::Target || tag == "Native")
    {
        right(ui, tag_pos, tag, 12., MUTED);
    }
    heading(ui, title + vec2(21., 0.), outcome, 13., color);
    label(ui, title + vec2(21., 18.), &gap, 13., TEXT);
    p.add(Shape::line(
        vec![
            end - vec2(19., 2.),
            end - vec2(15., -2.),
            end - vec2(11., 2.),
        ],
        Stroke::new(1.7, MUTED),
    ));
    if !b.enabled() || !b.sense.senses_click() {
        return;
    }

    let target = if !goal.is_finite() || goal < 0. {
        "Target unavailable".into()
    } else if goal != 0. && !(0.0000001..1000.).contains(&goal) {
        format!("Target {goal:e}%")
    } else {
        format!("Target {goal}%")
    };
    b.widget_info(|| {
        let source = if notice == Some("Saved") {
            "Saved. "
        } else if study.reopened {
            "Reopened. "
        } else {
            ""
        };
        let stop = if study.stopped == Stop::Target {
            reason.into()
        } else {
            format!("{outcome}. {reason}")
        };
        let gap = gap.to_lowercase().replace("% pot", "% of the starting pot");
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!("Solve details. {source}{method}. {stop}. Whole-game {gap}. {target}."),
        )
    });
    if notice.is_some() {
        ui.ctx()
            .accesskit_node_builder(b.id, |n| n.set_live(accesskit::Live::Polite));
    }
    let id = Popup::default_response_id(&b);
    let open = Popup::is_id_open(ui.ctx(), id);
    if b.clicked() || (open && ui.input(|i| i.key_pressed(Key::Escape))) {
        b.request_focus();
    } else if open && !b.has_focus() {
        Popup::close_id(ui.ctx(), id);
    }
    Popup::from_toggle_button_response(&b)
        .accessible_name("Solve details")
        .frame(
            Frame::new()
                .inner_margin(17)
                .corner_radius(12)
                .fill(PANEL)
                .stroke(Stroke::new(1., LINE)),
        )
        .show(|ui| {
            details(
                ui,
                study,
                &method,
                reason,
                color,
                &format!("{gap}   ·   {target}"),
            )
        });
    let expanded = Popup::is_id_open(ui.ctx(), id);
    ui.ctx().accesskit_node_builder(b.id, |n| {
        n.set_expanded(expanded);
        n.set_has_popup(accesskit::HasPopup::Dialog);
    });
}

fn details(ui: &mut Ui, study: &Study, method: &str, reason: &str, color: Color32, accuracy: &str) {
    let (size, progress) = match study.solved.method() {
        Method::Native => (vec2(272., 132.), format!("Est. {}", memory(study.mib))),
        Method::Compact(info) => {
            let elapsed = if info.progress.seconds < 0.001 {
                "<1 ms".to_owned()
            } else {
                format!("{:.3} s", info.progress.seconds)
            };
            (vec2(350., 235.), format!("{elapsed} to checkpoint"))
        }
    };
    let (_, r) = ui.allocate_space(size);
    let pos = |y| r.min + vec2(0., y);
    let unit = if study.iterations == 1 {
        "iteration"
    } else {
        "iterations"
    };
    let progress = format!("{} {unit}   ·   {progress}", study.iterations);
    let note = "The gap averages gains from changing play across the game. It can hide errors on one hand.";
    heading(ui, pos(9.), method, 18., TEXT);
    right(ui, r.right_top() + vec2(0., 9.), reason, 14., color);
    let width = ui
        .painter()
        .layout_no_wrap(accuracy.into(), bold(14.), color)
        .size()
        .x;
    heading(
        ui,
        pos(38.),
        accuracy,
        14. * (r.width() / width).min(1.),
        color,
    );
    label(ui, pos(60.), &progress, 14., TEXT);
    let explanation = r.with_min_y(pos(79.).y).with_max_y(pos(132.).y);
    paragraph(ui, explanation, note, MUTED);
    readout(ui, r.with_max_y(explanation.bottom()), "progress", || {
        format!("{method}. {reason}. {accuracy}. {progress}. {note}").replace('<', "below ")
    });
    ui.ctx().accesskit_node_builder(ui.layer_id().id, |n| {
        n.set_live(accesskit::Live::Polite);
        n.set_bounds(accesskit::Rect {
            x0: r.left().into(),
            y0: r.top().into(),
            x1: r.right().into(),
            y1: r.bottom().into(),
        });
    });
    if let Method::Compact(info) = study.solved.method() {
        compact_details(ui, r, info, study.wide);
    }
}

fn compact_details(ui: &Ui, r: Rect, info: &CompactInfo, wide: bool) {
    let pos = |y| r.min + vec2(0., y);
    let sharing = match (info.requested, info.storage) {
        (Mode::Physical, _) => "Kept separate as requested",
        (Mode::Suits, Mode::Physical) => "Requested, none eligible",
        (Mode::Suits, Mode::Suits) => "Requested and used",
    };
    let estimate = |bytes| memory(bytes as f64 / 1048576.);
    for (i, (name, value)) in [
        ("Suit sharing", sharing.to_owned()),
        ("Training tables", estimate(info.payload_bytes)),
        (
            "Tables without sharing",
            estimate(info.physical_payload_bytes),
        ),
        ("Solver estimate", estimate(info.estimated_bytes)),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 136. + i as f32 * 21.;
        label(ui, pos(y), name, 14., MUTED);
        right(ui, pos2(r.right(), pos(y).y), &value, 14., TEXT);
        readout(
            ui,
            rect(r.left(), pos(y).y - 10., r.width(), 20.),
            name,
            || format!("{name}. {value}"),
        );
    }
    let note = if wide {
        "Stock · Guarded · 240 s · Setup only can be saved"
    } else {
        "Includes reports. The app can use more memory."
    };
    label(ui, pos(224.), note, 14., MUTED);
    readout(ui, r.with_min_y(pos(214.).y), "budget", || note.into());
}
