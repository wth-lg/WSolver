//! A reversible scratch calculation over a measured opening, never a new solve.
mod pick;
mod show;
use super::*;
use wsolver::navigation::distribution::{ExchangeHand, OpeningExchange};

pub(super) const OPEN: &str = "Why mix?";
const BACK: &str = "Back to hands";

const EDIT: &str = "Choose hands";
const CANCEL: &str = "Cancel";
pub(super) struct Page {
    pick: Option<pick::Picker>,
    state: Result<Pair, String>,
    focus: Option<&'static str>,
}

struct Pair {
    terms: OpeningExchange,
    column: usize,
    labels: [String; 2],
    from: usize,
    to: usize,
    size: usize,
}

fn name(c: [Card; 2]) -> String {
    c.map(card_name).concat()
}

impl Pair {
    fn new(game: &Solved, first: [Card; 2]) -> Result<Self, String> {
        let rule = game.opening_rate().ok_or("Solve an overall rate first.")?;
        let root = &game.tree().decisions()[0];
        let chosen = &root.choices[rule.column];
        let label = action(&chosen.action, rule.column).0;
        if rule.target == 0. || rule.target == 1. {
            return Err(format!(
                "At {} overall, there is no room to move {label} between hands. Go back and try 50%.",
                percent(rule.target)
            ));
        }
        let mut best = None;
        let mut room = 0.;
        for other in &root.choices {
            if other.column == rule.column {
                continue;
            }
            let terms = game.opening_exchange(&other.key)?;
            let hands = terms.hands();
            let i = hands
                .iter()
                .position(|h| h.cards == first)
                .ok_or("No legal deal with this hand.")?;
            // Favor an example large enough to see. The selected hand
            // receives the move unless the other direction offers more room.
            let mut selected = None;
            for receive in [true, false] {
                for k in 0..hands.len() {
                    if k == i {
                        continue;
                    }
                    let (from, to) = if receive { (k, i) } else { (i, k) };
                    let available = hands[from].give().min(hands[to].take());
                    if available > room {
                        room = available;
                        selected = Some((from, to));
                    }
                }
                if room >= 0.01 {
                    break;
                }
            }
            if let Some((from, to)) = selected {
                let labels = [label.clone(), action(&other.action, other.column).0];
                let example = Self {
                    terms,
                    column: other.column,
                    labels,
                    from,
                    to,
                    size: 0,
                };
                if room >= 0.01 {
                    return Ok(example);
                }
                best = Some(example);
            }
        }
        if let Some(example) = best {
            return Ok(example);
        }
        Err(format!(
            "{} cannot exchange this move with another live hand. Try a different opening hand or rate.",
            name(first)
        ))
    }

    fn capacity(&self) -> f64 {
        let rows = self.terms.hands();
        rows[self.from].give().min(rows[self.to].take())
    }

    fn amount(&self) -> f64 {
        let room = self.capacity();
        match self.size {
            0 => room.min(0.01),
            1 => room * 0.5,
            _ => room,
        }
    }
}

impl Page {
    pub(super) fn new(game: &Solved, first: [Card; 2]) -> Self {
        Self {
            state: Pair::new(game, first),
            focus: Some(BACK),
            pick: None,
        }
    }

    pub(super) fn cancel(&mut self) -> bool {
        if self.pick.take().is_none() {
            return false;
        }
        self.focus = Some(EDIT);
        true
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        game: &Solved,
        s: f32,
    ) -> bool {
        if let Some(target) = self.focus
            && !ui.is_sizing_pass()
        {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
            self.focus = None;
        }
        let x = r.left();
        let y = r.top();
        let picking = self.pick.is_some();
        let title = if picking { "Choose a trade" } else { OPEN };
        heading(ui, pos2(x, y + 22.), title, 25. * s, TEXT);
        for (i, c) in study.board.iter().enumerate() {
            card(
                ui,
                rect(r.right() - 399. + i as f32 * 42., y + 1., 36., 50.),
                *c,
            );
        }
        let back = control(
            ui,
            rect(r.right() - 171., y + 3., 171., 42.),
            if picking { CANCEL } else { BACK },
            None,
            s,
        );
        match &mut self.state {
            Ok(pair) => {
                if let Some(picker) = &mut self.pick {
                    if picker.show(ui, r, pair, game, s) {
                        self.cancel();
                        ui.ctx().request_discard("Apply these opening hands");
                    }
                } else {
                    if control(ui, rect(r.right() - 584., y + 3., 168., 42.), EDIT, None, s) {
                        self.pick = Some(pick::Picker::new(pair));
                        self.focus = Some(CANCEL);
                        ui.ctx().request_discard("Select a new pair");
                    }
                    pair.show(ui, r, game, s);
                }
            }
            Err(reason) => note(ui, r.shrink2(vec2(40., 144.)), reason, 19. * s, GOLD),
        }
        back
    }
}
