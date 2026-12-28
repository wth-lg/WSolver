//! One cash decision. A draw selects only a display row, never a later world.
use super::{Explorer, Page, Profile, Start, amount, chance, setup::Mode, view};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};

pub(super) struct Trial {
    hand: usize,
    share: String,
    answer: Option<usize>,
}

fn draw(weights: &[f64], unit: f64) -> Option<usize> {
    let total = weights.iter().sum::<f64>();
    if total <= 0. || !total.is_finite() {
        return None;
    }
    let mut target = unit * total;
    let mut last = None;
    for (i, &w) in weights.iter().enumerate() {
        if w > 0. {
            if target < w {
                return Some(i);
            }
            last = Some(i);
            target -= w;
        }
    }
    last
}

impl Explorer {
    pub(super) fn street_line(&self) -> String {
        let street = self
            .tree
            .node(self.line.last().unwrap().node)
            .unwrap()
            .street();
        let mut moves = Vec::new();
        for pair in self.line.windows(2) {
            let node = self.tree.node(pair[0].node).unwrap();
            if node.street() == street
                && let Page::Decision { hands, .. } = &pair[0].page
            {
                let seat = node.actor().unwrap() + 1;
                let action = &hands[0].choices[pair[1].via].name;
                moves.push(format!("S{seat} {action}"));
            }
        }
        if moves.is_empty() {
            "First to act on this street. Paid includes the blinds.".into()
        } else {
            moves.join("  ·  ")
        }
    }

    pub(super) fn offer(&self) -> Option<Result<(), &'static str>> {
        let f = self.line.last()?;
        let Page::Decision { hands, .. } = &f.page else {
            return None;
        };
        if !matches!(&self.start, Start::Blinds(d) if matches!(d.mode, Mode::Fixed | Mode::Cash) && !d.prizes)
            || self.tree.node(f.node)?.board_len() == 0
        {
            return None;
        }
        Some(if hands.first()?.choices.len() < 2 {
            Err("Only one legal move. There is no choice to practice here.")
        } else if !f.mass.iter().any(|&w| w > 0.) {
            Err("No deals reach this decision. Practice is unavailable.")
        } else {
            Ok(())
        })
    }

    pub(super) fn begin(&mut self) {
        let f = self.line.last().unwrap();
        let Page::Decision { hands, .. } = &f.page else {
            return;
        };
        let actor = self.tree.node(f.node).unwrap().actor().unwrap();
        // Frame mass already includes removal and every seat's earlier actions.
        let bits = RandomState::new().hash_one(()) >> 11;
        let Some(i) = draw(&f.mass, bits as f64 / (1u64 << 53) as f64) else {
            return;
        };
        let combo = self.deals[i].combos()[actor];
        let hand = hands.iter().position(|h| h.combo == combo).unwrap();
        let mut own = 0.;
        let mut others = 0.;
        for (s, &w) in self.deals.iter().zip(&f.mass) {
            if s.combos()[actor] == combo {
                own += w;
            } else {
                others += w;
            }
        }
        self.trial = Some(Trial {
            hand,
            share: chance(own, own + others, others > 0.),
            answer: None,
        });
    }

    pub(super) fn practice(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) {
        let ready = ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !Popup::is_any_open(ui.ctx())
            && !ui.ctx().text_edit_focused()
            && ui.input(|i| {
                i.focused
                    && !i.events.iter().any(|e| {
                        matches!(
                            e,
                            Event::Key {
                                pressed: true,
                                repeat: true,
                                ..
                            }
                        )
                    })
            });
        let key = |k| ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if button(ui, row.with_max_x(row.left() + 145.), "Back to hand", None) || key(Key::Escape) {
            self.trial = None;
            ui.ctx().request_discard("Resume original decision");
            return;
        }
        heading(
            ui,
            row.left_center() + vec2(169., 0.),
            "Practice hand",
            20.,
            TEXT,
        );
        label(
            ui,
            row.left_center() + vec2(340., 0.),
            if self.lesson {
                "Six-seat side pot   ·   Chosen line"
            } else {
                "Selected boards   ·   Cash"
            },
            15.,
            BLUE,
        );
        right(
            ui,
            row.right_center(),
            "Esc to return   ·   No history saved",
            14.,
            MUTED,
        );
        let left = area.with_max_x(area.left() + area.width() * 0.462);
        let side = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        self.table(ui, left.shrink(18.));
        let r = side.shrink(20.);
        let f = self.line.last().unwrap();
        let node = self.tree.node(f.node).unwrap();
        let actor = node.actor().unwrap();
        let role = self.position(actor).0;
        let trial = self.trial.as_mut().unwrap();
        let Page::Decision { hands, .. } = &f.page else {
            unreachable!()
        };
        let h = &hands[trial.hand];
        let x = r.left();
        let y = r.top();
        let paid = node.committed()[actor];
        let left = self.stacks[actor] - paid;
        let due = node.bets().iter().max().unwrap() - node.bets()[actor];
        let price = due.min(left);
        let face = if due > left {
            format!("Facing {due}   ·   Call {price} all-in")
        } else if due > 0 {
            format!("Call {price} chips")
        } else {
            "No bet yet".into()
        };
        heading(
            ui,
            pos2(x, y + 14.),
            format!("Seat {}   ·   {role}", actor + 1),
            20.,
            TEXT,
        );
        right(ui, pos2(r.right(), y + 14.), &face, 16., GOLD);
        label(ui, pos2(x, y + 49.), &f.last, 14., MUTED);
        let w = ((r.height() - 360.) / 1.38).clamp(70., 96.);
        for (j, &c) in h.cards.iter().enumerate() {
            card(ui, rect(x + j as f32 * (w + 9.), y + 75., w, w * 1.35), c);
        }
        let text = pos2(x + 2. * w + 28., y + 98.);
        heading(ui, text, &h.name, 22., TEXT);
        label(
            ui,
            text + vec2(0., 32.),
            format!("{paid} paid   ·   {left} left"),
            16.,
            TEXT,
        );
        readout(
            ui,
            rect(x, y + 75., r.width(), w * 1.35),
            "practice hand",
            || {
                format!(
                    "Seat {}. {role}. {}. {face}. {paid} paid. {left} left.",
                    actor + 1,
                    card_names(&h.cards)
                )
            },
        );
        let top = y + 99. + w * 1.35;
        let Profile::Chips(report) = &self.profile else {
            unreachable!()
        };
        let Some(values) = report
            .row(h.row)
            .and_then(|row| row.action_ev)
            .filter(|v| v.iter().all(|x| x.is_finite()))
        else {
            paragraph(
                ui,
                r.with_min_y(top),
                "No measured values for this hand. Return to the line without a score.",
                GOLD,
            );
            return;
        };
        if let Some(answer) = trial.answer {
            let best = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let loss = best - values[answer];
            let result = if loss == 0. {
                "Best measured value".to_owned()
            } else {
                format!("{} chips below best", amount(loss, 3, false))
            };
            heading(
                ui,
                pos2(x, top + 8.),
                &result,
                19.,
                if loss == 0. { MINT } else { GOLD },
            );
            right(
                ui,
                pos2(r.right(), top + 8.),
                format!("Hand share  {}", trial.share),
                14.,
                MUTED,
            );
            for (i, c) in h.choices.iter().enumerate() {
                let cy = top + 51. + i as f32 * 38.;
                let col = if i == answer { BLUE } else { TEXT };
                label(
                    ui,
                    pos2(x, cy),
                    format!("{}{}", if i == answer { "You · " } else { "" }, c.name),
                    15.,
                    col,
                );
                right(ui, pos2(r.right() - 136., cy), &c.frequency, 15., col);
                right(
                    ui,
                    pos2(r.right(), cy),
                    format!("{} chips", c.value),
                    15.,
                    col,
                );
            }
            let child = self.tree.node(h.choices[answer].child).unwrap();
            let total = child.committed()[actor];
            let mut note = format!("You added {} for {total} total. ", total - paid);
            if self.lesson
                && actor == 1
                && let Some((main, side)) = view::lesson_pots(child)
            {
                note.push_str(&format!("Your all-in can win the {main}-chip main pot. The {side}-chip side pot is out of reach."));
            } else if matches!(h.choices[answer].action, super::Action::Fold) {
                note.push_str("Your chips stay in the pot and you give up any claim to it.");
            } else {
                note.push_str("Later moves follow the trained strategy.");
            }
            readout(ui, r.with_min_y(top), "practice feedback", || {
                let prices = h
                    .choices
                    .iter()
                    .map(|c| format!("{} {} {} chips", c.name, c.frequency, c.value))
                    .collect::<Vec<_>>()
                    .join(". ");
                format!(
                    "You chose {}. {result}. {note} Trained play and net chips from before blinds. {prices}. Rare lines can be unreliable.",
                    h.choices[answer].name
                )
            });
            paragraph(ui, r.with_min_y(top + 119.), note, TEXT);
            paragraph(
                ui,
                r.with_min_y(r.bottom() - 69.),
                "Percentages show trained play. Chips show average change from before blinds. Rare lines can be unreliable even when the game meets its target.",
                MUTED,
            );
        } else {
            heading(ui, pos2(x, top + 7.), "What would you play?", 20., TEXT);
            for (i, c) in h.choices.iter().enumerate() {
                let b = rect(x, top + 34. + i as f32 * 59., r.width(), 50.);
                let name = format!("{}    {}", i + 1, c.name);
                if (button(ui, b, &name, None) && ready) || key([Key::Num1, Key::Num2][i]) {
                    trial.answer = Some(i);
                    ui.ctx().request_discard("Show practice result");
                    return;
                }
            }
            paragraph(
                ui,
                r.with_min_y(top + 167.),
                if self.lesson && actor == 1 && due > left {
                    "You’re short. You can call a larger bet with your last chip. Try either move on this rare line without changing the hand."
                } else {
                    "This hand was drawn from deals that reached this line. Choose a move to compare chip values without changing the hand."
                },
                MUTED,
            );
        }
    }
}
