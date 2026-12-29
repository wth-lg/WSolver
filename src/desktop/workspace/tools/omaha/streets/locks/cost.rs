use super::{Policy, SEAT, Spot, announce};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::omaha::{
    deals::Seat,
    postflop::{Stop, sizing::Interval},
};

pub(super) struct Cost {
    seat: usize,
    range: Interval,
    provisional: bool,
}

// Every lock in this sheet changes the same seat at one decision.
// Restricting just that player cannot raise their minimax value. In
// prize play, third parties can also gain or lose, so this doesn't apply.
pub(super) fn estimate(
    spot: &Spot,
    seat: usize,
    first: Policy<'_>,
    locked: Policy<'_>,
) -> Option<Cost> {
    let (Policy::Chips(free), Policy::Chips(fixed)) = (first, locked) else {
        return None;
    };
    let actor = [Seat::Oop, Seat::Ip][seat];
    let a = free.solution();
    let b = fixed.solution();
    let original = Interval::from_responses(&spot.game, actor, &a.report.seats)?;
    let changed = Interval::from_responses(&spot.game, actor, &b.report.seats)?;
    let low = (original.low - changed.high).max(0.);
    let high = original.high - changed.low;
    (low <= high).then_some(Cost {
        seat,
        range: Interval { low, high },
        provisional: [a.stopped, b.stopped]
            .iter()
            .any(|s| !matches!(s, Stop::Target | Stop::Terminal)),
    })
}

impl Cost {
    pub(super) fn distinct(&self) -> bool {
        self.range.low > 0.
    }

    pub(super) fn show(&self, ui: &Ui, area: Rect, reason: Option<&str>) {
        let seat = SEAT[self.seat];
        let status = if self.provisional {
            "Provisional"
        } else {
            "Estimated"
        };
        let title = format!("{status} cost for {seat}");
        let low = (self.range.low * 1000.).floor() / 1000.;
        let high = (self.range.high * 1000.).ceil() / 1000.;
        let amount = if low > 0. {
            format!("{low:.3} to {high:.3} chips")
        } else {
            format!("Up to {high:.3} chips")
        };
        let y = area.top() + 9.;
        heading(ui, pos2(area.left(), y), &title, 15., TEXT);
        right(
            ui,
            pos2(area.right(), y),
            &amount,
            15.,
            if self.provisional { GOLD } else { TEXT },
        );
        let tip = reason.unwrap_or(if !self.distinct() {
            "A cost of zero is still possible. The remaining solver gaps can hide small changes."
        } else {
            "Both players can adjust elsewhere. The range allows for the remaining solver gaps."
        });
        paragraph(ui, area.with_min_y(y + 15.), tip, MUTED);
        announce(ui, area, || format!("{title}. {amount}. {tip}"));
    }
}
