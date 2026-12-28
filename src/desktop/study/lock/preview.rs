//! Price one draft against the original strategies. No training or pins.
use super::*;
use wsolver::navigation::response::{Change, Replacement};

pub(super) struct Request {
    pub index: usize,
    pub scope: Scope,
    pub selected: [Card; 2],
    pub mix: Vec<u32>,
}

pub(super) struct Impact {
    hands: usize,
    blocked: usize,
    absent: usize,
    share: f64,
    original: Vec<f64>,
    start: Change,
    line: Option<Change>,
    here: bool,
}

impl Request {
    pub(super) fn evaluate(self, solved: &Solved, stop: &AtomicBool) -> Result<Impact, String> {
        let deals = solved
            .distribution(self.index)?
            .ok_or("No deals reach this line.")?;
        let decision = deals.decision;
        let actor = decision.player;
        // The same full column order as Rule::lock, including unplayed actions.
        let strategy: Vec<_> = self.mix.iter().map(|&n| n as f32 / 10000.).collect();
        let mut edits = Vec::new();
        let mut original = vec![0.; decision.choices.len()];
        let mut share = 0.;
        let mut absent = 0;
        let mut blocked = 0;
        let mut covers_range = true;
        let report = &solved.solution().nodes[self.index];
        for (hand, row) in deals.hands[actor].iter().zip(&report.combos) {
            if !self.scope.includes(self.selected, hand.combo.cards) {
                covers_range &= hand.probability == 0.;
                continue;
            }
            if hand.reach == 0. {
                absent += 1;
            } else if hand.probability == 0. {
                blocked += 1;
            } else {
                // This marginal includes both reaches and card removal once.
                share += hand.probability;
                for (sum, &p) in original.iter_mut().zip(&row.strategy) {
                    *sum += hand.probability * f64::from(p);
                }
                edits.push(Replacement {
                    cards: hand.combo.cards,
                    strategy: &strategy,
                });
            }
        }
        if edits.is_empty() {
            return Err("No selected hand reaches this line with a compatible opponent.".into());
        }
        for p in &mut original {
            *p /= share;
        }
        let preview = solved.preview_river(decision, &edits, stop)?;
        let reply = 1 - actor;
        Ok(Impact {
            hands: edits.len(),
            blocked,
            absent,
            share: if covers_range { 1. } else { share },
            original,
            start: preview.root[reply],
            line: preview.line.map(|values| values[reply]),
            here: false,
        })
    }
}

pub(super) fn pct(p: f64) -> String {
    if p == 0. || p == 1. {
        format!("{:.0}%", p * 100.)
    } else if p > 0. && p < 0.00001 {
        format!("{:.2e}%", p * 100.)
    } else if p > 0.99999 && p < 1. {
        ">99.999%".into()
    } else {
        format!("{:.3}%", 100. * p)
    }
}

fn value(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if v.abs() < 0.0001 || v.abs() >= 10000. {
        format!("{v:+.3e}")
    } else {
        format!("{v:+.4}")
    }
}

impl Impact {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        study: &Study,
        index: usize,
        fields: &[String],
    ) -> bool {
        let node = &study.decisions[index];
        let d = &study.solved.tree().decisions()[index];
        let seat = ["In position", "Out of position"][d.player];
        let p = |x, y| r.min + vec2(x, y);
        heading(ui, p(0., 17.), format!("Reply · {seat}"), 20., TEXT);
        let back = button(
            ui,
            rect(r.right() - 164., r.top(), 164., 32.),
            "Compare decisions",
            None,
        );
        let caption = format!(
            "{} {}   ·   {} of deals here   ·   Line reach {}",
            self.hands,
            if self.hands == 1 { "hand" } else { "hands" },
            pct(self.share),
            pct(node.line_probability)
        );
        label(ui, p(0., 48.), &caption, 15., TEXT);
        let note = format!(
            "No own reach   {}     ·     Blocked by other range   {}     ·     Pot {} bb",
            self.absent,
            self.blocked,
            display_chips(node.pot)
        );
        label(ui, p(0., 69.), &note, 13., MUTED);
        let cols = [315., 443., 575.];
        label(ui, p(0., 95.), "Action (bb)", 14., MUTED);
        right(ui, p(cols[0], 95.), "Exact key", 14., MUTED);
        right(ui, p(cols[1], 95.), "Original mix", 14., MUTED);
        right(ui, p(cols[2], 95.), "Set per hand", 14., MINT);
        for c in &d.choices {
            let i = c.column;
            let y = 120. + i as f32 * 22.;
            let (mut name, color) = action(&node.actions[i], i);
            if c.action.kind == wsolver::navigation::Kind::Raise {
                name = format!("Raise to {}", display_chips(c.action.amount));
            }
            let original = pct(self.original[i]);
            let proposed = format!("{}%", fields[i].trim());
            label(ui, p(0., y), &name, 14., color);
            right(ui, p(cols[0], y), &c.key, 13., MUTED);
            right(ui, p(cols[1], y), &original, 14., TEXT);
            right(ui, p(cols[2], y), &proposed, 14., MINT);
            readout(
                ui,
                rect(r.left(), r.top() + y - 10., r.width(), 20.),
                ("mix", i),
                || {
                    format!(
                        "{name}, {}, weighted original {original}, set each hand to {proposed}",
                        c.key
                    )
                },
            );
        }
        let top = 240.;
        ui.painter()
            .hline(r.x_range(), r.top() + top + 39., Stroke::new(1., LINE));
        let header = if self.here {
            "EV per deal reaching this line (bb)"
        } else {
            "EV per starting river deal (bb)"
        };
        heading(ui, p(0., top), header, 17., TEXT);
        if index != 0 && self.line.is_some() {
            let title = if self.here {
                "Show river start"
            } else {
                "Show this line"
            };
            let toggle = keyed_button(
                ui,
                Rect::from_min_size(p(419., top - 16.), vec2(160., 32.)),
                title,
                None,
                "reach basis",
            );
            toggle.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
            if toggle.clicked() {
                self.here = !self.here;
                ui.ctx().request_discard("Change deal basis");
            }
        }
        let change = self.line.filter(|_| self.here).unwrap_or(self.start);
        for (x, title) in cols.into_iter().zip(["Original", "Draft", "Change"]) {
            right(ui, p(x, top + 29.), title, 14., MUTED);
        }
        let a = change.original;
        let b = change.candidate;
        for (i, (title, old, new, delta)) in [
            (
                "Keep current play",
                a.profile,
                b.profile,
                change.profile_delta(),
            ),
            (
                "Best reply",
                a.best_response,
                b.best_response,
                change.best_response_delta(),
            ),
            (
                "Gain from adapting",
                a.gain(),
                b.gain(),
                b.gain() - a.gain(),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = top + 55. + i as f32 * 26.;
            label(ui, p(0., y), title, 15., TEXT);
            right(ui, p(cols[0], y), value(old), 15., TEXT);
            right(ui, p(cols[1], y), value(new), 15., MINT);
            right(ui, p(cols[2], y), value(delta), 15., TEXT);
            readout(
                ui,
                Rect::from_min_size(p(0., y - 12.), vec2(r.width(), 24.)),
                ("values", i),
                || {
                    format!(
                        "{title}, original {}, draft {}, change {}",
                        value(old),
                        value(new),
                        value(delta)
                    )
                },
            );
        }
        let help = if self.here {
            "Earlier play stays fixed. Only the replying seat adapts here. EV counts from the river start."
        } else if index == 0 {
            "Only the replying seat adapts. Gain is the extra EV from switching to its best reply."
        } else {
            "The replying seat can also change earlier moves. Gain is best reply minus current play."
        };
        paragraph(
            ui,
            Rect::from_min_size(p(0., top + 127.), vec2(r.width(), 44.)),
            help,
            TEXT,
        );
        paragraph(
            ui,
            Rect::from_min_size(p(0., 406.), vec2(r.width(), 40.)),
            "Other hands of the edited seat stay fixed. Solve with lock trains both seats again, so unlocked hands can adjust.",
            MUTED,
        );
        let method = match study.solved.method() {
            Method::Native => "Native".to_string(),
            Method::Compact(info) => format!(
                "Compact · {}",
                crate::desktop::model::schedule_name(info.schedule)
            ),
        };
        label(
            ui,
            p(0., 454.),
            format!(
                "{method}   ·   No rake or prizes   ·   Target {}% pot   ·   Allow for rounding.",
                chips(study.solved.tree().spot().target_exploitability)
            ),
            13.,
            MUTED,
        );
        compare::status(ui, p(0., 477.), "Original", study.solved.solution());
        readout(ui, r, "reply", || {
            format!("{seat} replies. {caption}. {note}. {header}. {help}")
        });
        back
    }
}
