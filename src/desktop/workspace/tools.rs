mod tournament;

use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Tools {
    tournament: tournament::Tournament,
}

impl Tools {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let strip = body.with_max_y(body.top() + 26. + gap);
        let tab = strip.with_max_x(strip.left() + 166.);
        ui.painter().rect_filled(tab, 9, rgb(24, 57, 61));
        let center = tab.left_center() + vec2(20., 0.);
        for (i, y) in [-6., 0., 6.].into_iter().enumerate() {
            let w = 18. - i as f32 * 4.;
            ui.painter().rect_filled(
                Rect::from_center_size(center + vec2(0., y), vec2(w, 4.)),
                2,
                MINT,
            );
        }
        heading(
            ui,
            tab.left_center() + vec2(37., 0.),
            "Tournament ICM",
            15.,
            MINT,
        );
        label(
            ui,
            tab.right_center() + vec2(gap, 0.),
            if body.width() >= 1120. {
                "Compare chip stacks with expected prizes. In an all-in, each seat risks the smaller stack."
            } else {
                "Explore prize value. In an all-in, each seat risks the smaller stack."
            },
            15.,
            MUTED,
        );
        self.tournament
            .show(ui, body.with_min_y(strip.bottom() + gap), gap);
    }
}
