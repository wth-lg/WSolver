//! Read a paired price in words without turning it into a recommendation.
use super::{Action, Comparison, rate};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Guide {
    pub open: bool,
    fold: bool,
}

impl Guide {
    pub fn show(&mut self, ui: &Ui, r: Rect, c: &Comparison, hand: usize) {
        let original = &c.original;
        let actions = &original.actions;
        let base = actions
            .iter()
            .position(|a| matches!(a, Action::Call | Action::Check))
            .unwrap();
        let passive = if actions[base] == Action::Check {
            "check"
        } else {
            "call"
        };
        let mut choices = [(0, false, ""); 2];
        let mut n = 0;
        for (i, &a) in actions.iter().enumerate() {
            if i == base {
                continue;
            }
            let fold = a == Action::Fold;
            choices[n] = (i, fold, if fold { "Fold" } else { "Raise" });
            n += 1;
        }
        let choices = &choices[..n];
        let at = |y| r.min + vec2(0., y);
        let width = (r.width() - 8.) * 0.5;
        if choices.len() == 2 {
            for (index, &(_, fold, name)) in choices.iter().enumerate() {
                let tab = rect(r.left() + index as f32 * (width + 8.), r.top(), width, 35.);
                if button(
                    ui,
                    tab,
                    &format!("{name} vs {passive}"),
                    (fold == self.fold).then_some(MINT),
                ) {
                    self.fold = fold;
                    ui.ctx().request_discard("Explain this price");
                }
            }
        } else {
            heading(
                ui,
                at(17.),
                format!("{} vs {passive}", choices[0].2),
                17.,
                MINT,
            );
        }
        let &(action, _, name) = choices
            .iter()
            .find(|x| x.1 == self.fold)
            .unwrap_or(&choices[0]);
        let movement = if name == "Fold" { "Folding" } else { "Raising" };
        let against = if passive == "check" {
            "checking"
        } else {
            "calling"
        };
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
            heading(ui, text.min + vec2(0., 34.), &line, 15., TEXT);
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
        heading(ui, at(263.), confidence, 15., GOLD);
        paragraph(ui, r.with_min_y(at(283.).y), why, TEXT);
        paragraph(ui, r.with_min_y(at(335.).y), &note, MUTED);
        readout(ui, r.with_min_y(at(250.).y), "read estimates", || {
            format!("{confidence} {why} {note}")
        });
    }
}
