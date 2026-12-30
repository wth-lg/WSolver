//! Prices use fresh proposals shared by all actions at one decision.
use super::{Action, Line, Profile, Screen, bb, class, color, rate};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::{
    chart::Options,
    six::{Chart, Sampling},
};

#[derive(Default)]
pub(super) struct Prices {
    open: bool,
    pub(super) all: bool,
    node: Option<usize>,
    screen: Screen<Chart>,
}
impl Drop for Prices {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Prices {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        p: &Arc<Profile>,
        node: usize,
        line: &Line,
        hand: usize,
    ) -> bool {
        let tab = rect(r.right() - 132., r.top(), 132., 36.);
        if button(
            ui,
            tab,
            if self.open {
                "Show moves"
            } else {
                "Compare EV"
            },
            Some(BLUE),
        ) {
            self.open = !self.open;
            ui.ctx().request_discard("Toggle action values");
        }
        if !self.open {
            if matches!(self.screen, Screen::Running(_)) {
                self.screen.stop();
                self.node = None;
            }
            return false;
        }
        let b = r.with_min_y(r.top() + 123.);
        let header = b.with_max_y(b.top() + 36.);
        let body = b.with_min_y(header.bottom() + 10.);
        if self.node != Some(node) {
            self.screen.stop();
        }
        if self.screen.running(
            ui,
            header,
            body,
            "Measuring EV…",
            "Trying each move on fresh deals",
        ) {
            return true;
        }
        if self.node != Some(node) {
            let profile = p.clone();
            let actor = p.decision(node).unwrap().actor;
            let sampling = if line.iter().all(|&(_, a)| a == Action::Fold) {
                Sampling::Uniform
            } else if line.iter().any(|&(seat, _)| seat == actor) {
                Sampling::Balanced
            } else {
                Sampling::Focused
            };
            // Early actions have many continuations. Reserve both intervals
            // used by the whole-profile response check before measuring.
            let proposals = match line.len() {
                0 => 65_536,
                1 => 98_304,
                2 => 163_840,
                _ => 262_144,
            };
            let opts = Options {
                skip: 524_288 + 131_072,
                proposals,
                threads: 8,
                max_memory_mb: 128,
            };
            self.node = Some(node);
            self.screen = Screen::launch(move |cancel| {
                profile
                    .chart_with(node, opts, sampling, cancel)?
                    .ok_or("Measurement stopped.".into())
            });
            ui.ctx().request_discard("Measure this line");
        } else if let Screen::Ready(c) = &self.screen {
            let w = (b.width() - 8.) / 2.;
            for (i, name) in [format!("Hand   ·   {}", class(hand)), "Whole range".into()]
                .iter()
                .enumerate()
            {
                let tile = rect(b.left() + i as f32 * (w + 8.), b.top(), w, 36.);
                if button(ui, tile, name, (self.all == (i == 1)).then_some(MINT)) {
                    self.all = i == 1;
                    ui.ctx().request_discard("Change EV scope");
                }
            }
            draw(ui, body, c, if self.all { None } else { Some(hand) });
        } else if let Screen::Error(e) = &self.screen {
            paragraph(ui, body, e, GOLD);
            readout(ui, body, "price error", || e.clone());
            if button(ui, header, "Try again", Some(MINT)) {
                self.node = None;
                ui.ctx().request_repaint();
            }
        }
        true
    }
}

pub(super) fn signed(t: f64) -> String {
    if t.abs() < 0.001 {
        "0.000".to_owned()
    } else {
        format!("{:+.3}", t / 2.)
    }
}

fn frequency(p: f64) -> String {
    if p > 0. && p < 0.001 {
        if p < 0.000000005 {
            "<0.000001%".to_owned()
        } else {
            format!("{:.6}%", p * 100.)
        }
    } else if p > 1. {
        "over 100% (noise)".into()
    } else {
        rate(p)
    }
}

fn draw(ui: &Ui, r: Rect, c: &Chart, hand: Option<usize>) {
    let scope = hand.map_or_else(|| "Whole range".to_owned(), class);
    let row = hand.map_or(&c.total, |i| &c.classes[i]);
    let Some(v) = &row.conditional else {
        let msg = "These deals gave no estimate here. Try another hand or the whole range. A missing price is unknown.";
        paragraph(ui, r.with_min_y(r.top() + 12.), msg, GOLD);
        readout(ui, r, "missing EV", || msg.into());
        return;
    };
    let passive = c
        .actions
        .iter()
        .position(|a| matches!(a, Action::Check | Action::Call))
        .unwrap();
    let base = if c.actions[passive] == Action::Check {
        "Check"
    } else {
        "Call"
    };
    let contrast = format!("vs {base}");
    let col = |f: f32, y: f32| pos2(r.left() + r.width() * f - 9., r.top() + y);
    heading(ui, r.min + vec2(9., 14.), "Move", 14., MUTED);
    for (x, h) in [(0.48, "Net bb"), (0.76, contrast.as_str()), (1., "Gap SE")] {
        right(ui, col(x, 14.), h, 14., MUTED);
    }
    let mut spoken = format!("Estimated values for {scope}, in big blinds. ");
    for (i, &a) in c.actions.iter().enumerate() {
        let name = match a {
            Action::Fold => "Fold".into(),
            Action::Call => "Call".into(),
            Action::Check => "Check".into(),
            Action::RaiseTo(t) => format!("Raise to {}", bb(t)),
        };
        let net = signed(v.values[i].ticks);
        let (gap, se) = if i == passive {
            ("Base".into(), "—".into())
        } else {
            let pair = v.difference(i, passive).unwrap();
            (
                signed(pair.ticks),
                pair.standard_error
                    .map_or_else(|| "n/a".into(), |s| format!("{:.3}", s / 2.)),
            )
        };
        let top = 32. + i as f32 * 41.;
        let tile = rect(r.left(), r.top() + top, r.width(), 36.);
        ui.painter().rect_filled(tile, 7, WELL);
        heading(ui, tile.left_center() + vec2(9., 0.), &name, 15., color(a));
        for (x, s) in [(0.48, &net), (0.76, &gap), (1., &se)] {
            right(ui, col(x, top + 18.), s, 15., TEXT);
        }
        spoken += &format!("{name}, net {net}. ");
        if i != passive {
            spoken += &format!("Difference from {base} {gap}, standard error {se}. ");
        }
    }
    let y = 32. + c.actions.len() as f32 * 41. + 14.;
    let method = match c.sampling {
        Sampling::Uniform => "Uniform",
        Sampling::Focused => "Focused",
        Sampling::Balanced => "Mixed draws",
    };
    let source = format!(
        "{method}   ·   {} accepted   ·   {:.0} effective here",
        c.interval.accepted, v.effective_samples
    );
    let odds = c.line_probability.map_or_else(
        || "Unknown line frequency".into(),
        |p| format!("Estimated line frequency   {}", frequency(p)),
    );
    label(ui, r.min + vec2(0., y), &source, 14., TEXT);
    label(ui, r.min + vec2(0., y + 23.), &odds, 14., MUTED);
    let (caution, ink) = if v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0 {
        ("Includes untrained moves. ", GOLD)
    } else if v.effective_samples < 100. {
        ("Thin sample. ", GOLD)
    } else if row.training.counterfactual < 100 {
        ("Sparse training. ", GOLD)
    } else {
        ("", MUTED)
    };
    let note = format!(
        "{caution}Net EV is average profit including blinds. Gap SE is the standard error of the difference. It excludes training noise. No postflop bets."
    );
    paragraph(ui, r.with_min_y(r.top() + y + 43.), &note, ink);
    readout(ui, r, "values", || {
        format!("{spoken}{source}. {odds}. {note}")
    });
}
