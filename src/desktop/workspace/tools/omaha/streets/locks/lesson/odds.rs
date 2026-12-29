use super::{Example, Sheet, announce};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(in super::super) struct Odds {
    pub(super) draw: f64,
    pub(super) kings: f64,
}

impl Example {
    pub(in super::super) fn odds(&self, sheet: &Sheet) -> Option<Odds> {
        // The lesson gives the two hands equal prior weight. A free
        // holding can adapt, so use this explanation only with both fixed.
        let draw = sheet.hands.rows[self.draw].fixed.as_ref()?[1];
        let kings = sheet.hands.rows[1 - self.draw].fixed.as_ref()?[1];
        (draw + kings > 0.).then_some(Odds { draw, kings })
    }
}

impl Odds {
    pub(in super::super) fn show(&self, ui: &Ui, r: Rect, edge: f64) {
        let share = self.draw / (self.draw + self.kings);
        let (title, color) = if edge.abs() < 1e-10 {
            ("Calling and folding break even".into(), GOLD)
        } else {
            let (verb, color) = if edge > 0. {
                ("gains", MINT)
            } else {
                ("loses", CORAL)
            };
            let value = super::super::decimal(edge.abs(), if edge.abs() < 0.1 { 5 } else { 2 });
            (format!("Calling {verb} {value} chips"), color)
        };
        ui.painter().rect_filled(r, 12, WELL);
        let pad = r.shrink(16.);
        let x = pad.left();
        let y = pad.top();
        heading(ui, pos2(x, y + 9.), &title, 18., color);

        let chance = format!("{} of bets are bluffs", super::super::pct(share));
        let target = "Break even at 1 in 3";
        label(ui, pos2(x, y + 42.), &chance, 15., TEXT);
        right(ui, pos2(pad.right(), y + 42.), target, 15., GOLD);

        let track = rect(x, y + 60., pad.width(), 10.);
        let p = ui.painter();
        p.rect_filled(track, 5, LINE);
        if share > 0. {
            p.rect_filled(track.with_max_x(x + pad.width() * share as f32), 5, color);
        }
        let tick = x + pad.width() / 3.;
        p.line_segment(
            [
                pos2(tick, track.top() - 5.),
                pos2(tick, track.bottom() + 5.),
            ],
            Stroke::new(2., GOLD),
        );

        let count = |p: f64| {
            format!("{:.2}", p * 100.)
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        let counts = format!(
            "With 100 of each hand, expect {} bluffs in {} bets.\nYou win 200 against the draw and lose 100 against kings.",
            count(self.draw),
            count(self.draw + self.kings)
        );
        paragraph(ui, pad.with_min_y(y + 86.), &counts, MUTED);
        announce(ui, r, || format!("{title}. {chance}. {target}. {counts}"));
    }
}
