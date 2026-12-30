//! Read a paired price in words without turning it into a recommendation.
mod samples;
use super::{Action, Comparison, Prices, bb, rate};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Guide {
    pub open: bool,
    pub(super) samples: bool,
    selected: Option<usize>,
}

impl Guide {
    fn comparison(&mut self, ui: &Ui, r: Rect, actions: &[Action]) -> (usize, usize) {
        let (base, _) = super::super::reference(actions);
        let mut pairs = Vec::with_capacity(4);
        for i in 0..actions.len() {
            if i != base {
                pairs.push((i, base));
            }
        }
        let two = matches!(actions, [.., Action::RaiseTo(_), Action::RaiseTo(_)]);
        if two {
            pairs.push((actions.len() - 1, actions.len() - 2));
        }
        // Start with the two sizes when both are available, otherwise
        // show the raise against a call or check before explaining folds.
        let selected = self.selected.get_or_insert(pairs.len() - 1);
        let label = |i: usize| match actions[i] {
            Action::Fold if base == i => "fold".to_owned(),
            Action::Fold => "Fold".to_owned(),
            Action::Call => "call".to_owned(),
            Action::Check => "check".to_owned(),
            Action::RaiseTo(t) if two => bb(t),
            Action::RaiseTo(_) => "Raise".to_owned(),
        };
        let width = (r.width() + 6.) / pairs.len() as f32;
        for (i, &(a, b)) in pairs.iter().enumerate() {
            let choice = format!("{} vs {}", label(a), label(b));
            if pairs.len() == 1 {
                heading(ui, r.min + vec2(0., 17.), choice, 17., MINT);
            } else {
                let tab = rect(r.left() + i as f32 * width, r.top(), width - 6., 35.);
                if button(ui, tab, &choice, (*selected == i).then_some(MINT)) {
                    *selected = i;
                    ui.ctx().request_discard("Explain this price");
                }
            }
        }
        pairs[*selected]
    }

    pub fn show(&mut self, ui: &Ui, r: Rect, c: &Comparison, hand: usize, prices: &mut Prices) {
        let original = &c.original;
        let actions = original.actions.as_slice();
        let at = |y| r.min + vec2(0., y);
        let (action, base) = self.comparison(ui, r, actions);
        let two = matches!(actions, [.., Action::RaiseTo(_), Action::RaiseTo(_)]);
        let (name, movement) = match actions[action] {
            Action::Fold => ("Fold".into(), "Folding".into()),
            Action::RaiseTo(t) if two => (
                format!("Raise to {} bb", bb(t)),
                format!("Raising to {} bb", bb(t)),
            ),
            _ => ("Raise".into(), "Raising".into()),
        };
        let against = match actions[base] {
            Action::RaiseTo(t) => format!("{} bb", bb(t)),
            Action::Check => "checking".to_owned(),
            Action::Fold => "folding".to_owned(),
            Action::Call => "calling".to_owned(),
        };
        let back = r.with_min_y(r.bottom() - 35.);
        if button(
            ui,
            back,
            if self.samples {
                "Back to guide"
            } else {
                "Compare samples"
            },
            None,
        ) {
            self.samples = !self.samples;
            ui.ctx().request_discard("Compare price samples");
        }
        if self.samples {
            let area = r.with_min_y(at(47.).y).with_max_y(back.top() - 6.);
            let header = area.with_max_y(area.top() + 36.);
            if let Some(quick) = prices.measure(
                ui,
                header,
                area.with_min_y(header.bottom() + 8.),
                original.node,
            ) {
                samples::show(ui, area, c, quick, hand, action, base);
            }
            return;
        }
        let mut warning = None;
        let mut thin = false;
        let mut close = false;
        let mut effective = None;
        for (i, (label, chart)) in [("Original", &c.original), ("Trained here", &c.retrained)]
            .into_iter()
            .enumerate()
        {
            let row = &chart.classes[hand];
            let tile = Rect::from_min_size(at(47. + 100. * i as f32), vec2(r.width(), 92.));
            ui.painter().rect_filled(tile, 10, WELL);
            let text = tile.shrink(12.);
            let count = row.training.counterfactual;
            thin |= count < 100;
            let stats = row.conditional.as_ref();
            let freq = stats.and_then(|s| s.mix.as_ref()).map_or_else(
                || "No rate".into(),
                |mix| format!("{name} {}", rate(mix[action])),
            );
            heading(ui, text.min + vec2(0., 7.), label, 16., TEXT);
            right(ui, text.right_top() + vec2(0., 7.), &freq, 16., MINT);
            let pair = stats.and_then(|s| {
                effective = Some(s.effective_samples);
                if s.prefix_fallback + s.actor_fallback + s.suffix_fallback > 0 {
                    warning = Some("Untrained moves enter these estimates.");
                }
                s.difference(action, base)
            });
            let (line, error) = if let Some(gap) = pair {
                let bb = gap.ticks * 0.5;
                let line = if bb.abs() < 0.0005 {
                    format!("{movement} and {against} were within 0.001 bb.")
                } else {
                    let direction = if bb > 0. { "more" } else { "less" };
                    format!(
                        "{movement} earned {:.3} bb {direction} than {against}.",
                        bb.abs()
                    )
                };
                if let Some(se) = gap.standard_error {
                    close |= gap.ticks.abs() <= 2. * se;
                }
                (
                    line,
                    gap.standard_error
                        .map_or_else(|| "unknown".into(), |s| format!("{:.3} bb", s / 2.)),
                )
            } else {
                (
                    "No price for this hand on these deals.".into(),
                    "unknown".into(),
                )
            };
            heading(
                ui,
                text.min + vec2(0., 34.),
                &line,
                if two { 14. } else { 15. },
                TEXT,
            );
            let support = format!("{count} supporting deals   ·   Gap SE {error}");
            crate::desktop::paint::label(
                ui,
                text.min + vec2(0., 61.),
                &support,
                14.,
                if count < 100 { GOLD } else { MUTED },
            );
            readout(ui, tile, ("read strategy", i), || {
                format!("{label}. {freq}. {line} {support}.")
            });
        }
        let confidence = if effective.is_none_or(|n| n < 100.) {
            "Too few effective deals to rely on the gap."
        } else if let Some(msg) = warning {
            msg
        } else if close {
            "At least one gap is within two standard errors."
        } else if thin {
            "A frequency rests on fewer than 100 deals."
        } else {
            "Compare how often a move is used with what it earns."
        };
        let node = c
            .continuation
            .original()
            .tree()
            .node(original.node)
            .unwrap();
        let fixed = node
            .choices()
            .enumerate()
            .filter(|(i, _)| *i == base || *i == action)
            .all(|(_, (a, n))| a == Action::Fold || n.actor().is_none());
        let why = if fixed {
            "These moves leave your payout fixed for each deal. Frequencies can change while prices stay the same."
        } else {
            "Earlier moves stay fixed. Players can change their replies, so the same move can earn a different amount."
        };
        let test = effective.map_or_else(
            || "No effective deals.".into(),
            |n| format!("Both rows use the same {n:.0} effective deals."),
        );
        let note =
            format!("{test} SE is the standard error of the gap. It excludes training noise.");
        heading(ui, at(258.), confidence, 15., GOLD);
        paragraph(ui, r.with_min_y(at(274.).y), why, TEXT);
        paragraph(ui, r.with_min_y(at(319.).y), &note, MUTED);
        readout(
            ui,
            r.with_min_y(at(250.).y).with_max_y(back.top() - 3.),
            "read estimates",
            || format!("{confidence} {why} {note}"),
        );
    }
}
