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
    details: bool,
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
            details: false,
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
        scale: f32,
    ) -> bool {
        let node = &study.decisions[index];
        let d = &study.solved.tree().decisions()[index];
        let seat = ["In position", "Out of position"][d.player];
        let p = |x, y| r.min + vec2(x, y);
        let end = r.width();
        let title = format!("Reply · {seat}");
        heading(ui, p(0., 19.), &title, 20. * scale, TEXT);
        let back = control(
            ui,
            rect(r.right() - 200., r.top(), 200., 38.),
            "Compare decisions",
            None,
            scale,
        );
        let footer = r.height() - 140.;
        if self.details {
            self.mix(ui, r, study, index, fields, scale);
        } else {
            self.result(ui, r.with_max_y(r.top() + footer), index, &title, scale);
        }
        let caption = format!(
            "{} {}   ·   {} of deals here",
            self.hands,
            if self.hands == 1 { "hand" } else { "hands" },
            pct(self.share)
        );
        let reach = format!(
            "Line reach {}   ·   Pot {} bb",
            pct(node.line_probability),
            display_chips(node.pot)
        );
        label(ui, p(0., footer + 18.), &caption, 15. * scale, TEXT);
        label(ui, p(0., footer + 44.), &reach, 14. * scale, MUTED);
        readout(
            ui,
            rect(r.left(), r.top() + footer, end, 58.),
            "coverage",
            || format!("{caption}. {reach}"),
        );
        if toggle(
            ui,
            rect(r.right() - 170., r.top() + footer + 10., 170., 40.),
            ["Mix details", "Show result"],
            &mut self.details,
            scale,
        ) {
            ui.ctx().request_discard("Show preview details");
        }
        let method = match study.solved.method() {
            Method::Native => "Native".to_string(),
            Method::Compact(info) => format!(
                "Compact · {}",
                crate::desktop::model::schedule_name(info.schedule)
            ),
        };
        let target = chips(study.solved.tree().spot().target_exploitability);
        let context = format!("{method}   ·   No rake or prizes   ·   Target {target}% pot");
        let (gap, stop, color) = compare::status_text("Study", study.solved.solution());
        label(ui, p(0., footer + 78.), &context, 14. * scale, MUTED);
        label(ui, p(0., footer + 103.), &gap, 14. * scale, TEXT);
        right(ui, p(end, footer + 103.), &stop, 14. * scale, color);
        let warning = "The gap covers the whole game. Rare lines can be less reliable.";
        label(ui, p(0., footer + 128.), warning, 14. * scale, MUTED);
        readout(
            ui,
            rect(r.left(), r.top() + footer + 65., end, 75.),
            "study status",
            || format!("{context}. {gap}. {stop}. {warning}"),
        );
        back
    }

    fn result(&mut self, ui: &Ui, r: Rect, index: usize, title: &str, scale: f32) {
        let p = |x, y| r.min + vec2(x, y);
        let end = r.width();
        let basis = if self.here {
            "When this line is reached"
        } else {
            "Per starting river deal"
        };
        heading(ui, p(0., 76.), basis, 19. * scale, TEXT);
        if index != 0 && self.line.is_some() {
            let labels = ["Show this line", "Show river start"];
            if toggle(
                ui,
                rect(r.right() - 174., r.top() + 56., 174., 40.),
                labels,
                &mut self.here,
                scale,
            ) {
                ui.ctx().request_discard("Change deal basis");
            }
        }
        let help = if self.here {
            "Earlier moves are fixed. Only the replying player can adapt here."
        } else if index == 0 {
            "Only the replying player adapts. Your other hands stay fixed."
        } else {
            "Only the replying player adapts. They can change earlier moves too."
        };
        note(
            ui,
            rect(r.left(), r.top() + 105., end, 48.),
            help,
            15. * scale,
            TEXT,
        );
        let change = self.line.filter(|_| self.here).unwrap_or(self.start);
        let a = change.original;
        let b = change.candidate;
        let band = rect(r.left(), r.top() + 158., end, 74.);
        ui.painter().rect_filled(band, 10, WELL);
        heading(ui, p(16., 181.), "Gain from adapting", 18. * scale, TEXT);
        label(
            ui,
            p(16., 211.),
            "Best reply minus current play against this mix",
            14. * scale,
            MUTED,
        );
        let gain = format!("{} bb", value(b.gain()));
        ui.painter().text(
            p(end - 16., 195.),
            Align2::RIGHT_CENTER,
            &gain,
            fit(ui, &gain, 26. * scale, end - 372.),
            MINT,
        );
        readout(ui, rect(r.left(), r.top(), end, 232.), "reply", || {
            format!(
                "{title}. {basis}. {help} Gain from adapting, best reply minus current play in the draft, {gain}."
            )
        });
        let cols = [end - 246., end - 124., end - 4.];
        label(
            ui,
            p(0., 260.),
            "EV from river start (bb)",
            14. * scale,
            MUTED,
        );
        for (x, name) in cols.into_iter().zip(["Original", "Draft", "Change"]) {
            right(ui, p(x, 260.), name, 14. * scale, MUTED);
        }
        let rows = [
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
        ];
        let step = (r.height() - 280.) / 3.;
        for (i, (name, old, new, delta)) in rows.into_iter().enumerate() {
            let y = 278. + step * i as f32;
            ui.painter()
                .hline(r.x_range(), r.top() + y, Stroke::new(1., LINE));
            let mid = y + step / 2.;
            label(ui, p(0., mid), name, 15. * scale, TEXT);
            right(ui, p(cols[0], mid), value(old), 15. * scale, TEXT);
            right(ui, p(cols[1], mid), value(new), 15. * scale, MINT);
            right(ui, p(cols[2], mid), value(delta), 15. * scale, TEXT);
            readout(
                ui,
                rect(r.left(), r.top() + y, end, step),
                ("values", i),
                || {
                    format!(
                        "{name}, original {}, draft {}, change {} big blinds",
                        value(old),
                        value(new),
                        value(delta)
                    )
                },
            );
        }
    }

    fn mix(&self, ui: &Ui, r: Rect, study: &Study, index: usize, fields: &[String], scale: f32) {
        let node = &study.decisions[index];
        let d = &study.solved.tree().decisions()[index];
        let p = |x, y| r.min + vec2(x, y);
        let end = r.width();
        heading(ui, p(0., 76.), "Edited hands", 19. * scale, TEXT);
        let note_text = format!(
            "No own reach   {}     ·     Blocked by other range   {}",
            self.absent, self.blocked
        );
        note(
            ui,
            rect(r.left(), r.top() + 101., end, 30.),
            &note_text,
            15. * scale,
            MUTED,
        );
        let cols = [end - 254., end - 120., end - 4.];
        label(ui, p(0., 156.), "Action (bb)", 14. * scale, MUTED);
        for (x, title) in cols
            .into_iter()
            .zip(["Exact key", "Original mix", "Set per hand"])
        {
            right(ui, p(x, 156.), title, 14. * scale, MUTED);
        }
        let step = ((r.height() - 368.) / d.choices.len() as f32).min(52.);
        for c in &d.choices {
            let i = c.column;
            let y = 174. + step * i as f32;
            let mid = y + step / 2.;
            let (mut name, color) = action(&node.actions[i], i);
            if c.action.kind == wsolver::navigation::Kind::Raise {
                name = format!("Raise to {}", display_chips(c.action.amount));
            }
            let original = pct(self.original[i]);
            let proposed = format!("{}%", fields[i].trim());
            ui.painter()
                .hline(r.x_range(), r.top() + y, Stroke::new(1., LINE));
            ui.painter().text(
                p(0., mid),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 15. * scale, cols[0] * 0.52),
                color,
            );
            ui.painter().text(
                p(cols[0], mid),
                Align2::RIGHT_CENTER,
                &c.key,
                fit(ui, &c.key, 14. * scale, cols[0] * 0.46),
                TEXT,
            );
            right(ui, p(cols[1], mid), &original, 15. * scale, TEXT);
            right(ui, p(cols[2], mid), &proposed, 15. * scale, MINT);
            readout(
                ui,
                rect(r.left(), r.top() + y, end, step),
                ("mix", i),
                || {
                    format!(
                        "{name}, {}, weighted original {original}, set each hand to {proposed}",
                        c.key
                    )
                },
            );
        }
        note(
            ui,
            rect(r.left(), r.bottom() - 190., end, 48.),
            "Original mixes weight each hand by its share of deals here. The draft sets the same mix for each live hand in scope.",
            14. * scale,
            TEXT,
        );
    }
}
