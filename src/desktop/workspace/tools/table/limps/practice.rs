//! Conceal both the training mix and the paired prices until a move is chosen.
mod session;
use super::{Action, FULL, Lesson, Node, Screen, Setup, bb, class, example, seats};
use crate::desktop::paint::*;
use eframe::egui::*;
use session::Page;
use std::sync::Arc;
use wsolver::table::sampled::six::{Drill, Grade, Outcome};

#[derive(Default)]
pub(super) struct Practice {
    screen: Screen<Hand>,
}
impl Drop for Practice {
    fn drop(&mut self) {
        self.screen.stop();
    }
}
struct Hand {
    drill: Drill,
    hand: usize,
    page: Page,
    history: Vec<(usize, Grade)>,
}

impl<T: Setup> Lesson<T> {
    pub(super) fn start_practice(&mut self) {
        let id = self.profile.tree().replay(&self.line).unwrap().index();
        let p = Arc::clone(&self.profile);
        let selected = self.hand;
        self.practice.screen = Screen::launch(move |stop| {
            let drill = p.drill(id, stop)?.ok_or("Practice stopped.")?;
            let hand = if drill.eligible().contains(&selected) {
                selected
            } else {
                drill
                    .draw(0.5, &[])
                    .ok_or("No hand has enough support in both samples.")?
            };
            Ok(Hand {
                drill,
                hand,
                page: Page::Ask,
                history: Vec::new(),
            })
        });
    }
    pub(super) fn practicing(&mut self, ui: &Ui, row: Rect, left: Rect, right: Rect) -> bool {
        let active = &mut self.practice.screen;
        if matches!(active, Screen::First) {
            return false;
        }
        if active.running(
            ui,
            row,
            left.union(right),
            "Preparing practice…",
            "Checking hands on two separate sets of deals",
        ) {
            return true;
        }
        let exit = button(ui, row.with_min_x(row.right() - 132.), "Back to pot", None)
            || (ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)));
        if exit {
            self.practice = Practice::default();
            ui.ctx().request_discard("Finish practice");
            return true;
        }
        heading(ui, row.left_center(), "Practice this spot", 19., TEXT);
        let node = self.profile.tree().replay(&self.line).unwrap();
        seats::draw(ui, left, node, &self.line, T::THREE_BETS);
        panel(ui, right);
        let r = right.shrink(22.);
        match active {
            Screen::Error(msg) => {
                heading(
                    ui,
                    r.min + vec2(0., 18.),
                    "No score for this spot",
                    22.,
                    GOLD,
                );
                paragraph(ui, r.with_min_y(r.top() + 62.), msg.as_str(), TEXT);
                let tip = "A scored hand needs 100 supporting training deals, all suit combinations and at least 100 effective deals in both price checks. Fewer players have acted at the start, so more hands usually qualify.";
                paragraph(ui, r.with_min_y(r.top() + 142.), tip, MUTED);
                readout(ui, r.with_max_y(r.bottom() - 64.), "no practice", || {
                    format!("No score for this spot. {msg} {tip}")
                });
                if !self.line.is_empty()
                    && button(
                        ui,
                        r.with_min_y(r.bottom() - 48.),
                        "Practice first to act",
                        Some(MINT),
                    )
                {
                    self.line.clear();
                    self.start_practice();
                    ui.ctx().request_discard("Practice the first seat");
                }
            }
            Screen::Ready(h) => {
                if let Some(hand) = h.round(ui, row, r, node, self.hand) {
                    self.practice = Practice::default();
                    self.hand = hand;
                    self.prices = super::prices::Prices::new(&self.profile);
                    ui.ctx().request_discard("Study this hand");
                }
            }
            _ => (),
        }
        true
    }
}

fn label_for(node: Node<'_>, idx: usize) -> String {
    let (a, child) = node.choices().nth(idx).unwrap();
    let seat = node.actor().unwrap();
    let add = bb(child.bets()[seat] - node.bets()[seat]);
    match a {
        Action::Fold => "Fold".into(),
        Action::Call => format!("Call {add} bb"),
        Action::Check => "Check".into(),
        Action::RaiseTo(t) => {
            let name = if node.bets().iter().any(|&b| b > 2) {
                "3-bet"
            } else {
                "Raise"
            };
            format!("{name} to {} bb", bb(t))
        }
    }
}

impl Hand {
    fn show(&mut self, ui: &Ui, r: Rect, node: Node<'_>, selected: usize) {
        let c = &self.drill.samples()[0];
        let at = |y| r.min + vec2(0., y);
        let cards = example(self.hand);
        for (i, card_id) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * 51., r.top(), 46., 64.),
                card_id,
            );
        }
        let title = format!("{}   ·   {}", class(self.hand), FULL[c.actor]);
        let paid = bb(node.bets()[c.actor]);
        let sub = format!(
            "{paid} bb already in   ·   {} hands eligible",
            self.drill.eligible().len()
        );
        heading(ui, at(15.) + vec2(113., 0.), &title, 20., TEXT);
        label(ui, at(45.) + vec2(113., 0.), &sub, 14., MUTED);
        readout(ui, r.with_max_y(r.top() + 70.), "hidden hand", || {
            format!("{title}. Sample cards, {}. {sub}", card_names(&cards))
        });
        let current = match self.page {
            Page::Answer => self.history.last(),
            Page::Review(i) => self.history.get(i),
            _ => None,
        };
        if let Some(&(_, grade)) = current {
            self.feedback(ui, r.with_min_y(r.top() + 88.), node, grade);
            return;
        }
        heading(ui, at(103.), "Which move would you play?", 21., TEXT);
        let allow_keys = ui.is_enabled() && ui.memory(|m| m.allows_interaction(ui.layer_id()));
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4];
        for (i, (action, next)) in node.choices().enumerate() {
            let mut name = format!("{}    {}", i + 1, label_for(node, i));
            if let Action::RaiseTo(_) = action {
                name.push_str(&format!(
                    "    ·    Add {} bb",
                    bb(next.bets()[c.actor] - node.bets()[c.actor])
                ));
            }
            let tile = rect(r.left(), at(138. + 57. * i as f32).y, r.width(), 48.);
            if button(ui, tile, &name, None)
                || allow_keys && ui.input_mut(|input| input.consume_key(Modifiers::NONE, keys[i]))
            {
                let grade = self
                    .drill
                    .grade(self.hand, i)
                    .expect("eligible class and legal move");
                self.history.push((self.hand, grade));
                self.page = Page::Answer;
                ui.ctx().request_discard("Show both prices");
                return;
            }
        }
        let hint = if !self.history.is_empty() || self.drill.eligible().contains(&selected) {
            "Pick a move or press its number. We compare the same options on two sets of cards. No postflop bets."
        } else {
            "The selected hand had too little support. Try this one instead. No postflop bets."
        };
        let bottom = r.with_min_y(r.bottom() - 66.);
        paragraph(ui, bottom, hint, MUTED);
        readout(ui, bottom, "choices", || {
            format!("Which move would you play? {hint}")
        });
    }

    fn feedback(&self, ui: &Ui, r: Rect, node: Node<'_>, g: Grade) {
        let at = |y| r.min + vec2(0., y);
        let (title, ink) = match g.outcome {
            Outcome::Ahead => ("Ahead on both samples", MINT),
            Outcome::Behind => ("Another move earned more", GOLD),
            Outcome::Unresolved => ("Too close to grade", BLUE),
        };
        heading(ui, at(12.), title, 21., ink);
        let choice = label_for(node, g.chosen);
        let other = label_for(node, g.other);
        let pair = format!("You chose {choice}   ·   Compared with {other}");
        label(ui, at(45.), &pair, 15., TEXT);
        let mut answer = format!("{title}. {pair}. ");
        for (i, d) in g.differences.iter().enumerate() {
            let tile = Rect::from_min_size(at(70. + 74. * i as f32), vec2(r.width(), 66.));
            ui.painter().rect_filled(tile, 9, WELL);
            let line = format!("Sample {}   ·   Your move {:+.3} bb", i + 1, d.ticks / 2.);
            let se = format!(
                "Gap standard error   {:.3} bb",
                d.standard_error.unwrap() / 2.
            );
            heading(ui, tile.min + vec2(14., 19.), &line, 16., TEXT);
            label(ui, tile.min + vec2(14., 45.), &se, 14., MUTED);
            answer.push_str(&format!("{line}. {se}. "));
        }
        let note = "Positive favors your move. A clear result needs a gap over two standard errors on both samples. Both use the same training and no postflop bets.";
        let body = r.with_max_y(r.bottom() - 50.);
        paragraph(ui, body.with_min_y(at(226.).y), note, MUTED);
        readout(ui, body, "feedback", || format!("{answer}{note}"));
    }
}
