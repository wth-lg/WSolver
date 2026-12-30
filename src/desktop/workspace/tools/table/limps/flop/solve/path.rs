//! Inspect a public line without seeing any private deal.
mod deck;
mod inspect;
mod joint;
use super::super::play::spot::Drill;
use super::super::{FULL, SHORT, bb, contributions};
use super::{Study, name};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::Action;

pub(super) struct Path {
    line: Vec<(usize, Action)>,
    drill: Option<Box<Drill>>,
    deck: Option<Box<deck::Picker>>,
    pair: [u8; 2],
    inspect: Option<Box<inspect::Review>>,
}

fn key(ui: &Ui, k: Key) -> bool {
    ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|m| m.consume_key(Modifiers::NONE, k))
}

fn verb(action: Action, price: u32) -> String {
    match action {
        Action::Check => "Check".into(),
        Action::Fold => "Fold".into(),
        Action::Call => format!("Call {} bb", bb(price)),
        Action::RaiseTo(_) => format!("Bet {} bb", bb(price)),
    }
}

impl Path {
    pub(super) fn new(pair: [u8; 2]) -> Self {
        Self {
            pair,
            deck: None,
            drill: None,
            inspect: None,
            line: Vec::new(),
        }
    }
    pub(super) fn facing_bet(
        study: &Arc<Study>,
        pair: [u8; 2],
        continue_to_turn: Option<[u8; 3]>,
    ) -> Result<Self, String> {
        let mut path = Self::new(pair);
        let root = study.plan().tree().root();
        let blind = root.actor().ok_or("No player to check.")?;
        let checked = root
            .play(blind, Action::Check)
            .map_err(|_| "No check available.")?;
        let button = checked.actor().ok_or("No player to bet.")?;
        let (bet, reply) = checked
            .choices()
            .find(|(a, _)| matches!(a, Action::RaiseTo(_)))
            .ok_or("No bet available.")?;
        if reply.actor() != Some(blind) || reply.play(blind, Action::Call).is_err() {
            return Err("This line has no big blind call.".into());
        }
        path.line.extend([(blind, Action::Check), (button, bet)]);
        if let Some(board) = continue_to_turn {
            path.line.push((blind, Action::Call));
            path.deck = Some(Box::new(deck::Picker::four_of_spades(
                pair, study, &path.line, board,
            )?));
        } else {
            path.drill = Some(Box::new(Drill::new(study, &path.line, pair)));
        }
        Ok(path)
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: [u8; 3],
        study: &Arc<Study>,
    ) -> bool {
        if let Some(drill) = &mut self.drill {
            if drill.show(ui, row, left, side, board, study) {
                self.drill = None;
                ui.ctx().request_discard("Resume the public line");
            }
            return false;
        }
        if let Some(panel) = &mut self.inspect {
            if panel.show(ui, row, left, side, board, study) {
                self.inspect = None;
                ui.ctx().request_discard("Return to the current actor");
            }
            return false;
        }
        if let Some(deck) = &mut self.deck {
            if deck.show(ui, row, [left, side], board, study, &self.line) {
                self.deck = None;
                ui.ctx().request_discard("Return to actions");
            }
            return false;
        }
        let f = study.plan().start();
        let title = format!(
            "{:?}   ·   {}   ·   Follow actions",
            f.street(),
            name(study.rule())
        );
        heading(ui, row.left_center(), &title, 17., TEXT);
        readout(ui, row.with_max_x(row.right() - 452.), "line title", || {
            title.clone()
        });
        let slot = |i: f32| rect(row.right() - 146. - i * 154., row.top(), 146., row.height());
        if button(ui, slot(0.), "Back to hand", None) || key(ui, Key::Escape) {
            return true;
        }
        if !self.line.is_empty() {
            if button(ui, slot(1.), "Undo move", Some(BLUE)) || key(ui, Key::ArrowLeft) {
                self.line.pop();
                ui.ctx().request_discard("Undo move");
                return false;
            }
            if button(ui, slot(2.), "Start over", None) {
                self.line.clear();
                ui.ctx().request_discard("Start this street again");
                return false;
            }
        }

        panel(ui, side);
        let b = side.shrink(18.);
        let pos = |y| pos2(b.left(), b.top() + y);
        let track = b.with_min_y(b.top() + 96.).with_max_y(b.bottom() - 81.);
        let mut node = study.plan().tree().root();
        let pitch = (track.height() / 11.).clamp(20., 35.);
        let mut log = String::new();
        if self.line.is_empty() {
            let first = "Choose how each player acts. No private cards are shown.";
            let hint = "Press P to play as the current seat. Use ← to undo a move or Esc to return to the opening hand.";
            paragraph(ui, track.with_max_y(track.top() + 64.), first, TEXT);
            paragraph(ui, track.with_min_y(track.top() + 66.), hint, MUTED);
            log = format!("{first} {hint}");
        } else {
            heading(ui, pos(79.), "Seat", 13., MUTED);
            heading(ui, pos(79.) + vec2(69., 0.), "Move", 13., MUTED);
            right(ui, pos2(b.right(), pos(79.).y), "Pot after", 13., MUTED);
        }
        for (i, &(seat, action)) in self.line.iter().enumerate() {
            let child = node.play(seat, action).unwrap();
            let paid = child.committed()[seat] - node.committed()[seat];
            let what = verb(action, paid);
            let after = bb(child.committed().iter().sum());
            let y = track.top() + (i as f32 + 0.5) * pitch;
            let ink = if i + 1 == self.line.len() { MINT } else { TEXT };
            heading(ui, pos2(b.left(), y), SHORT[seat], 14., ink);
            label(ui, pos2(b.left() + 69., y), &what, 14., ink);
            right(ui, pos2(b.right(), y), format!("{after} bb"), 14., ink);
            log.push_str(&format!(" {} {what}. Pot {after} bb.", FULL[seat]));
            node = child;
        }
        contributions(ui, left, f, board, node.committed(), node.live_mask());
        let mut cta = None;
        let pot: u32 = node.committed().iter().sum();
        let (who, cost) = if let Some(s) = node.actor() {
            if button(ui, slot(3.), "Inspect range", Some(MINT)) {
                self.inspect = Some(Box::new(inspect::Review::new(
                    study,
                    node.index(),
                    self.pair,
                )));
                ui.ctx().request_discard("See this player's range");
                return false;
            }
            if button(
                ui,
                rect(b.right() - 139., b.top() - 4., 139., 35.),
                "Practice here",
                Some(MINT),
            ) || key(ui, Key::P)
            {
                self.drill = Some(Box::new(Drill::new(study, &self.line, self.pair)));
                ui.ctx().request_discard("Play as this seat");
                return false;
            }
            let mut price = 0;
            for (i, (action, child)) in node.choices().enumerate() {
                let paid = child.committed()[s] - node.committed()[s];
                if action == Action::Call {
                    price = paid;
                }
                let width = (b.width() - 10.) / 2.;
                let tile = rect(
                    b.left() + (width + 10.) * i as f32,
                    b.bottom() - 50.,
                    width,
                    50.,
                );
                if button(ui, tile, &verb(action, paid), Some([BLUE, MINT][i]))
                    || key(ui, [Key::Num1, Key::Num2][i])
                {
                    cta = Some((s, action));
                }
            }
            let cost = if price > 0 {
                format!(
                    "{} bb to call   ·   {} bb after calling",
                    bb(price),
                    bb(pot + price)
                )
            } else {
                "Free to check   ·   No raises in this tree".into()
            };
            (format!("{} to act", FULL[s]), cost)
        } else if node.live_mask().count_ones() == 1 {
            let s = node.live_mask().trailing_zeros() as usize;
            (
                format!("{} wins", FULL[s]),
                format!(
                    "{} bb returned   ·   +{} bb net",
                    bb(pot),
                    bb(pot - node.committed()[s])
                ),
            )
        } else {
            let done = f.community().len() == 5
                || node.committed().iter().enumerate().any(|(s, &paid)| {
                    node.live_mask() & (1 << s) != 0 && paid >= f.game().stacks[s]
                });
            if done {
                (
                    "Showdown".into(),
                    "Betting is over. The private cards decide the winner.".into(),
                )
            } else {
                let label = if f.community().len() == 3 {
                    "Choose turn"
                } else {
                    "Choose river"
                };
                if button(ui, b.with_min_y(b.bottom() - 50.), label, Some(MINT))
                    || key(ui, Key::Enter)
                {
                    self.deck = Some(Box::new(deck::Picker::new(self.pair, study)));
                    ui.ctx().request_discard("Continue from this line");
                    return false;
                }
                (
                    "Round complete".into(),
                    format!(
                        "{} players remain   ·   {} bb in the pot",
                        node.live_mask().count_ones(),
                        bb(pot)
                    ),
                )
            }
        };
        heading(ui, pos(14.), &who, 21., TEXT);
        label(ui, pos(44.), &cost, 14., MUTED);
        readout(ui, b.with_max_y(track.bottom()), "public moves", || {
            format!("{who}. {}. {}", cost.trim_end_matches('.'), log.trim())
        });
        if let Some(choice) = cta {
            self.line.push(choice);
            ui.ctx().request_discard("Next seat");
        }
        false
    }
}
