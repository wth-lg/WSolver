//! Imported strategies stay outside Study and the personal Practice journal.
use super::*;
use crate::desktop::model::{Decision, display_chips};
use chop_solver::cards::Card;
use files::portable::Document;
use std::hash::{BuildHasher, RandomState};
use wsolver::Stop;

pub(super) struct Drill {
    source: String,
    line: String,
    board: Vec<Card>,
    node: Decision,
    hand: usize,
    round: usize,
    answer: Option<usize>,
    focus: bool,
}

impl Drill {
    pub fn new(file: Box<Document>) -> Result<Box<Self>, String> {
        let node = file.drill_decision()?;
        let hand = draw(&node);
        let status = if file.summary.stopped == Stop::Target {
            "Target met"
        } else {
            "Provisional"
        };
        Ok(Box::new(Self {
            source: format!("From file   ·   {}   ·   {status}", review::method(&file)),
            line: file.decision,
            board: file.summary.board,
            node,
            hand,
            round: 1,
            answer: None,
            focus: true,
        }))
    }

    pub fn show(&mut self, ctx: &Context) -> bool {
        let modal = Modal::new(Id::unique("file drill"))
            .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL))
            .show(ctx, |ui| {
                ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
                    node.set_modal();
                    node.set_label("Private drill from file");
                });
                ui.set_width(600.);
                ui.spacing_mut().item_spacing.y = 8.;
                ui.push_id((self.round, self.answer), |ui| self.question(ui))
                    .inner
            });
        modal.inner || modal.should_close()
    }

    fn question(&mut self, ui: &mut Ui) -> bool {
        let node = &self.node;
        let hand = &node.hands[self.hand];
        ui.label(
            RichText::new(format!("{}   ·   Hand {} of 5", self.source, self.round))
                .color(GOLD)
                .font(bold(15.)),
        );
        ui.label(RichText::new(&self.line).color(TEXT).font(bold(19.)));
        let (_, row) = ui.allocate_space(vec2(600., 76.));
        for (cards, x) in [
            (self.board.as_slice(), row.left()),
            (hand.cards.as_slice(), row.right() - 118.),
        ] {
            for (i, &c) in cards.iter().enumerate() {
                card(ui, rect(x + i as f32 * 62., row.top(), 56., 74.), c);
            }
        }
        readout(ui, row, "cards", || {
            format!(
                "Board, {}. Your hand, {}.",
                card_names(&self.board),
                card_names(&hand.cards)
            )
        });
        ui.label(format!(
            "Pot now   {} bb     ·     {} bb behind     ·     Your hand on the right",
            display_chips(node.pot),
            display_chips(node.behind)
        ));
        ui.separator();
        let first = std::mem::take(&mut self.focus);
        let mut selected = None;
        if self.answer.is_some() {
            ui.label("File strategy   ·   Frequency and net expected value for your hand");
        } else {
            ui.label("What would you play?   ·   Click or press a number   ·   Amounts in bb");
        }
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        for (i, a) in node.actions.iter().enumerate() {
            let (name, color) = study_action(a, i);
            let (_, r) = ui.allocate_space(vec2(600., 36.));
            if let Some(choice) = self.answer {
                let ink = if choice == i { MINT } else { TEXT };
                let you = if choice == i { "Your choice" } else { "" };
                let value = hand.ev[i];
                let amount = if value == 0. {
                    "0".into()
                } else if value.abs() < 0.000001 {
                    format!("{value:+.2e}")
                } else if value.abs() < 0.001 {
                    format!("{value:+.6}")
                } else {
                    format!("{value:+.3}")
                };
                let frequency = frequency(f64::from(hand.frequency[i]));
                label(ui, r.left_center(), &name, 16., ink);
                right(ui, r.left_center() + vec2(245., 0.), &frequency, 16., ink);
                right(
                    ui,
                    r.left_center() + vec2(440., 0.),
                    format!("{amount} bb"),
                    16.,
                    ink,
                );
                right(ui, r.right_center(), you, 15., ink);
                readout(ui, r, i, || {
                    format!("{name}, {frequency}, {amount} bb. {you}")
                });
            } else {
                let text = format!("{}   {name}", i + 1);
                let click = button(ui, r, &text, Some(color));
                if first && i == 0 {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(&text)));
                }
                if !first
                    && !repeating(ui)
                    && (click
                        || ui
                            .input(|input| input.modifiers.is_none() && input.key_pressed(keys[i])))
                {
                    selected = Some(i);
                }
            }
        }
        ui.separator();
        ui.label(
            "Based on the supplied strategy. Hands can repeat. No scores or Practice history.",
        );
        let (_, row) = ui.allocate_space(vec2(600., 40.));
        let back = button(
            ui,
            row.with_max_x(row.left() + 172.),
            "Back to solutions",
            None,
        );
        if let Some(choice) = selected {
            self.answer = Some(choice);
            self.focus = true;
            ui.ctx().request_discard("Show the file strategy");
        } else if self.answer.is_some() {
            let again = self.round == 5;
            let title = if again { "Practise again" } else { "Next hand" };
            if button(ui, row.with_min_x(row.right() - 158.), title, Some(MINT))
                && !first
                && !repeating(ui)
            {
                self.round = if again { 1 } else { self.round + 1 };
                self.hand = draw(node);
                self.answer = None;
                self.focus = true;
                ui.ctx().request_discard("New question");
            }
            if first {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
            }
        }
        back && !repeating(ui)
    }
}

// Sample with replacement from hands with values, weighted by legal deal mass.
fn draw(node: &Decision) -> usize {
    let bits = RandomState::new().hash_one(()) >> 11;
    let mass: f64 = node.hands.iter().map(|h| h.deal_share).sum();
    let mut remaining = bits as f64 / (1u64 << 53) as f64 * mass;
    node.hands
        .iter()
        .position(|hand| {
            remaining -= hand.deal_share;
            remaining < 0.
        })
        .unwrap_or(node.hands.len() - 1)
}
