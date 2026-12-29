//! The same pot, payment and action labels for both sources of flop practice.
pub(super) mod play;

use super::{
    model::{chips, display_chips},
    paint::*,
};
use eframe::egui::*;
use wsolver::navigation::{Action, Decision, Kind, Next};

pub(super) const SEAT: [&str; 2] = ["OOP", "IP"];

#[derive(Default, Clone)]
pub(super) struct Line {
    pub(super) seats: [&'static str; 2],
    pub(super) title: String,
    pub(super) paid: [f32; 2],
    pub(super) actor: String,
    pub(super) receipt: String,
    pub(super) actions: Vec<Move>,
}

#[derive(Clone)]
pub(super) struct Move {
    pub(super) name: String,
    pub(super) color: Color32,
    pub(super) payment: String,
}

// All native amounts include prior payments, even on a fold. Only smooth
// arithmetic roundoff when subtracting, never an explicit opening size.
fn payment(a: Action, paid: f32) -> String {
    if paid == 0. {
        chips(a.amount)
    } else {
        display_chips(a.amount - paid)
    }
}

pub(super) fn move_name(a: Action, paid: f32) -> String {
    match a.kind {
        Kind::Raise => format!("Raise to {}", chips(a.amount)),
        Kind::AllIn if paid > 0. => format!("All-in to {}", chips(a.amount)),
        Kind::Call => format!("Call {}", payment(a, paid)),
        _ => action(&a, 0).0,
    }
}

impl Line {
    /// Follow the exact tree keys in native decision order. Only display names vary.
    pub(super) fn describe(
        decisions: &[Decision],
        start: f32,
        stack: f32,
        seats: [&'static str; 2],
    ) -> Vec<Self> {
        let mut lines = vec![Line::default(); decisions.len()];
        lines[0].title = "Flop start".into();
        for d in decisions {
            let p = d.player;
            let paid = lines[d.index].paid;
            let seat = seats[p];
            lines[d.index].seats = seats;
            let position = ["Out of position", "In position"][p];
            let pot = start + paid[0] + paid[1];
            let call = d.choices.iter().find(|c| c.action.kind == Kind::Call);
            let price = match call {
                Some(c) => {
                    let due = c.action.amount - paid[p];
                    format!(
                        "{} bb to call   ·   {} bb after calling",
                        payment(c.action, paid[p]),
                        display_chips(pot + due)
                    )
                }
                None => "Free check".into(),
            };
            lines[d.index].actor = format!("{position} to act  ·  {seat}");
            lines[d.index].receipt = format!(
                "{seat} paid {} bb   ·   {} bb behind   ·   Pot {} bb   ·   {price}",
                chips(paid[p]),
                display_chips(stack - paid[p]),
                display_chips(pot)
            );
            for c in &d.choices {
                let name = move_name(c.action, paid[p]);
                if let Next::Decision(next) = c.next {
                    let title = if d.index == 0 {
                        format!("{seat} {name}")
                    } else {
                        format!("{}  ›  {seat} {name}", lines[d.index].title)
                    };
                    lines[next].title = title;
                    lines[next].paid = paid;
                    lines[next].paid[p] = c.action.amount;
                }
                lines[d.index].actions.push(Move {
                    name,
                    color: action(&c.action, c.column).1,
                    payment: format!("Pay {} bb now", payment(c.action, paid[p])),
                });
            }
        }

        lines
    }
}

pub(super) fn percent(p: f64) -> String {
    let value = p * 100.;
    if p == 0. {
        "0%".into()
    } else if value < 0.000001 {
        format!("{value:.3e}%")
    } else if p < 1. && value >= 99.99999995 {
        ">99.9999999%".into()
    } else {
        let digits = if value < 0.0001 { 9 } else { 7 };
        let s = format!("{value:.digits$}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    }
}
pub(super) fn fit(ui: &Ui, r: Rect, text: &str, size: f32, color: Color32) {
    let mut job = text::LayoutJob::simple_singleline(text.into(), bold(size), color);
    job.wrap = epaint::text::TextWrapping::truncate_at_width(r.width());
    let g = ui.painter().layout_job(job);
    if g.elided {
        ui.interact(r, ui.make_persistent_id(("details", text)), Sense::hover())
            .on_hover_text(text);
    }
    ui.painter()
        .galley(r.left_center() - vec2(0., g.size().y / 2.), g, color);
}

pub(super) fn frequency(p: f64) -> String {
    if (p > 0. && p < 0.00001) || (p < 1. && p > 0.999995) {
        percent(p)
    } else {
        format!("{:.3}%", p * 100.)
    }
}

pub(super) fn gap(p: f64) -> String {
    if (p > 0. && p < 0.00001) || p >= 1000. {
        format!("{p:.2e}%")
    } else {
        format!("{p:.5}%")
    }
}

pub(super) fn bb(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.0001 || x.abs() >= 1e5 {
        format!("{x:.3e}")
    } else {
        format!("{x:.4}")
    }
}

pub(super) fn primary(ui: &Ui, p: Pos2, title: &str, focus: bool) -> bool {
    let b = button_response(ui, rect(p.x, p.y, 164., 44.), title, Some(MINT));
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), title));
    if focus {
        b.request_focus();
    }
    b.clicked()
}
