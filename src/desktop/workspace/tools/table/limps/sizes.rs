//! The opening menu belongs to the game. Replace its study only on success.
use super::{Action, FULL, Lesson, Line, Rule, Screen, bb, class, methods, train};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::sampled::{
    Options,
    six::{EXAMPLE, TWO_SIZES},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Totals(u32, Option<u32>);

pub(super) const BASE: Totals = Totals(5, None);

impl Totals {
    pub(super) fn amounts(self) -> impl Iterator<Item = u32> {
        std::iter::once(self.0).chain(self.1)
    }
    pub(super) fn high(self) -> u32 {
        self.1.unwrap_or(self.0)
    }
    pub(super) fn removed(self, line: &Line) -> Option<usize> {
        line.iter()
            .position(|(_, a)| matches!(a,Action::RaiseTo(t) if !self.amounts().any(|x|x==*t)))
    }
    pub(super) fn options(self) -> Options {
        if self.1.is_some() { TWO_SIZES } else { EXAMPLE }
    }

    fn preview(self, ui: &Ui, r: Rect, previous: Option<&Lesson>) {
        let at = |y| r.min + vec2(0., y);
        let rule = previous.map_or(Rule::Linear, |p| p.profile.rule());
        let o = self.options();
        let count = methods::grouped(u64::from(o.batches) * o.batch_size as u64);
        let schedule = format!("{}   ·   {count} training deals", methods::name(rule));
        heading(ui, at(10.), "WHAT YOU ADD", 13., MINT);
        heading(ui, at(46.), "Cost to each blind", 23., TEXT);
        let mut details = vec![];
        for (i, t) in self.amounts().enumerate() {
            let tile = Rect::from_min_size(at(76. + i as f32 * 79.), vec2(r.width(), 70.));
            ui.painter().rect_filled(tile, 10, WELL);
            let name = format!("Raise to {} bb", bb(t));
            let price = format!(
                "Small blind adds {} bb   ·   Big blind adds {} bb",
                bb(t - 1),
                bb(t - 2)
            );
            heading(ui, tile.min + vec2(14., 21.), &name, 17., [GOLD, CORAL][i]);
            label(ui, tile.min + vec2(14., 49.), &price, 14., TEXT);
            details.push(format!("{name}. {price}."));
        }
        let context = if let Some(p) = previous {
            let hand = class(p.hand);
            if let Some(i) = self.removed(&p.line) {
                let seat = FULL[p.line[i].0];
                let Action::RaiseTo(t) = p.line[i].1 else {
                    unreachable!()
                };
                format!(
                    "Keep {hand}. {seat} will act again because the raise to {} bb is gone.",
                    bb(t)
                )
            } else {
                format!("Keep {hand} and the current action sequence.")
            }
        } else {
            "Start with KQo in the big blind after five calls.".to_owned()
        };
        let note = "Fresh strategies for every seat. No reraises, rake or postflop bets.";
        heading(ui, at(255.), &schedule, 16., TEXT);
        paragraph(ui, r.with_min_y(at(282.).y), &context, MUTED);
        paragraph(ui, r.with_min_y(at(332.).y), note, MUTED);
        readout(
            ui,
            r.with_max_y(r.bottom() - 56.),
            "preview opening",
            || {
                format!(
                    "Cost to each blind. {} {schedule}. {context} {note}",
                    details.join(" ")
                )
            },
        );
    }
}

pub(super) struct Editor {
    selected: Totals,
    pub(super) pending: Screen<Lesson>,
}

impl Editor {
    pub(super) fn new(selected: Totals) -> Self {
        Self {
            selected,
            pending: Screen::First,
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        previous: Option<&Lesson>,
    ) -> bool {
        heading(ui, row.left_center(), "Opening raises", 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 145.), "Go back", None)
            || (ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return true;
        }
        let left = area.with_max_x(area.center().x - gap * 0.5);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let r = left.shrink(22.);
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(10.), "SIX SEATS   ·   100 BB EACH", 13., MINT);
        heading(ui, at(46.), "Choose your raise sizes", 23., TEXT);
        let help = "Pick one total or give each player two options before anyone raises. Each amount includes any chips already posted.";
        paragraph(ui, r.with_min_y(at(77.).y), help, MUTED);
        readout(ui, r.with_max_y(at(128.).y), "opening help", || {
            format!("Six seats, 100 big blinds each. {help}")
        });
        let w = (r.width() - 10.) * 0.5;
        for (i, (text, totals)) in [
            ("2.5 bb only", BASE),
            ("5 bb only", Totals(10, None)),
            ("2.5 and 5 bb", Totals(5, Some(10))),
            ("2 and 2.5 bb", Totals(4, Some(5))),
        ]
        .into_iter()
        .enumerate()
        {
            let tile = Rect::from_min_size(
                at(140. + (i / 2) as f32 * 56.) + vec2((i % 2) as f32 * (w + 10.), 0.),
                vec2(w, 46.),
            );
            if button(ui, tile, text, (self.selected == totals).then_some(BLUE)) {
                self.selected = totals;
                ui.ctx().request_discard("Preview raise amounts");
            }
        }
        let tip = if matches!(self.pending, Screen::Error(_)) {
            "Training stopped. No changes were made. Try again or go back."
        } else if previous.is_some() {
            "Training again replaces prices and extra training. Go back to keep this study unchanged."
        } else {
            "Two sizes let you compare their payoffs in the same game. Both moves use the same deals."
        };
        let tip_area = r.with_min_y(r.bottom() - 60.);
        paragraph(
            ui,
            tip_area,
            tip,
            if matches!(self.pending, Screen::Error(_)) {
                GOLD
            } else {
                MUTED
            },
        );
        readout(ui, tip_area, "change study", || tip.to_owned());
        let r = right.shrink(22.);
        self.selected.preview(ui, r, previous);
        if button(
            ui,
            r.with_min_y(r.bottom() - 46.),
            "Train with sizes",
            Some(MINT),
        ) {
            self.pending = train(self.selected, previous);
            ui.ctx().request_discard("Train a new opening game");
        }
        false
    }
}
