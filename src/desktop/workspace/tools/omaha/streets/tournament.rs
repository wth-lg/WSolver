use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tournament {
    Weak40,
    Weak55,
}

impl Tournament {
    pub fn controls(self, ui: &Ui, r: Rect, chips: &mut bool) -> Option<Self> {
        let w = (r.width() - 8.) / 2.;
        for (i, (name, is_chips)) in [("Prizes", false), ("Chips", true)].into_iter().enumerate() {
            let area = rect(r.left() + i as f32 * (w + 8.), r.top() + 81., w, 33.);
            let active = *chips == is_chips;
            if button(ui, area, name, active.then_some(MINT)) && !active {
                *chips = is_chips;
                ui.ctx().request_discard("Compare Omaha strategies");
            }
        }
        label(
            ui,
            r.min + vec2(0., 211.),
            "IP starts with eights",
            14.,
            TEXT,
        );
        for (i, (name, option)) in [("40%", Self::Weak40), ("55%", Self::Weak55)]
            .into_iter()
            .enumerate()
        {
            let area = rect(r.right() - 142. + 74. * i as f32, r.top() + 197., 68., 28.);
            if button(ui, area, name, (self == option).then_some(BLUE)) && self != option {
                return Some(option);
            }
        }
        None
    }
}

pub(super) fn explain(ctx: &Context) -> bool {
    let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(16);
    let dialog = Modal::new(Id::unique("Omaha prizes"))
        .frame(frame)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(478., 365.));
            let p = |y| r.min + vec2(0., y);
            heading(ui, p(12.), "Why can a profitable call cost prizes?", 21., TEXT);
            for (y, title, text) in [
                (55., "One pot, three players",
                    "Both players paid 10 chips and have 30 left. The third sits out with 20 chips. \
                     The independent chip model (ICM) uses the stacks after each outcome to estimate \
                     everyone’s share of the prizes."),
                (153., "Suppose IP always bets both hands",
                    "With 40% eights and 60% flushes, calling averages +4 chips. \
                     But losing chips hurts more than winning as many helps. \
                     In prizes, calling averages −8.02222 and folding gives −5.66667."),
                (251., "Now compare the trained strategies",
                    "IP can check some eights instead of bluffing. Switch between Prizes and Chips after \
                     Bet 20 to see how the mix changes. Each solve uses its own betting frequencies."),
            ] {
                heading(ui, p(y), title, 16., MINT);
                paragraph(ui, Rect::from_min_size(p(y + 15.), vec2(r.width(), 68.)), text, TEXT);
            }
            button(ui, rect(r.right() - 108., r.bottom() - 32., 108., 32.), "Got it", Some(MINT))
        });
    !dialog.inner && !dialog.should_close()
}
