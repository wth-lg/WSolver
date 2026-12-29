mod decision;
mod table;

use super::*;
use crate::desktop::fields;
use chop_solver::cards::{Card, card_name, parse_card};
use wsolver::{
    table::{Action, streets::Node},
    three::physical::{Analysis, Deck as CardsLeft, Outcome, Reading},
};

fn bb(ticks: u32) -> String {
    (f64::from(ticks) / 100.).to_string()
}

fn frequency(p: f64) -> String {
    if p > 0. && p < 0.00001 {
        "<0.001%".into()
    } else if p < 1. && p > 0.99999 {
        ">99.999%".into()
    } else if p <= 0. || p >= 1. {
        format!("{:.0}%", p * 100.)
    } else {
        format!("{:.3}%", p * 100.)
    }
}

fn net_bb(v: f64) -> String {
    if v == 0. {
        "0.000".into()
    } else if v.abs() < 0.0005 {
        "≈ 0.000".into()
    } else if v.abs() >= 1e5 {
        format!("{v:+.2e}")
    } else {
        format!("{v:+.3}")
    }
}

struct Step {
    id: usize,
    board: Vec<Card>,
    label: String,
}

pub(super) struct Walk {
    history: Vec<Step>,
    result: Arc<Solution>,
    budget: usize,
    read: Option<Reading>,
    job: Option<Job<Reading>>,
    error: Option<String>,
    card: String,
}

impl Walk {
    pub fn new(ui: &Ui, result: &Arc<Solution>, budget: usize) -> Self {
        let game = result.profile.game();
        let step = Step {
            id: 0,
            board: game.cards().start().to_owned(),
            label: "Start of hand".into(),
        };
        let mut w = Self {
            history: vec![step],
            result: result.clone(),
            budget,
            job: None,
            read: None,
            error: None,
            card: String::new(),
        };
        w.refresh(ui);
        w
    }

    fn refresh(&mut self, ui: &Ui) {
        self.read = None;
        self.card.clear();
        self.error = None;
        let p = self.history.last().unwrap();
        let (id, board) = (p.id, p.board.clone());
        let result = self.result.clone();
        let budget = self.budget;
        match Job::start(ui.ctx().clone(), move |cancel, _| {
            result.profile.read(id, &board, budget, cancel)
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
        ui.ctx().request_discard("Read a three-way decision");
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32) -> bool {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(value) => self.read = Some(value),
                Err(e) => self.error = Some(e),
            }
        }
        let left = r.with_max_x(r.left() + (r.width() * 0.36).clamp(338., 420.));
        let right = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let current = self.history.last().unwrap();
        let game = self.result.profile.game();
        let node = game.tree().node(current.id).unwrap();
        let l = left.shrink(16.);
        let r = right.shrink(20.);
        table::paint(ui, l, game, node, current);
        let y = l.bottom() - 39.;
        if button(ui, rect(l.left(), y, 108., 39.), "Summary", None) {
            return true;
        }
        if let Some(job) = &self.job {
            if button(
                ui,
                rect(l.right() - 125., y, 125., 39.),
                "Stop reading",
                None,
            ) {
                job.stop();
            }
        } else if self.history.len() > 1 {
            let back = button(ui, rect(l.right() - 93., y, 93., 39.), "Back", None);
            let restart = button(
                ui,
                rect(l.left() + 115., y, l.width() - 215., 39.),
                "Restart",
                None,
            );
            if restart || back {
                self.history
                    .truncate(if restart { 1 } else { self.history.len() - 1 });
                self.refresh(ui);
                return false;
            }
        }
        let next = match &self.read {
            Some(Reading::Act(a)) => decision::show(ui, r, current, node, a),
            Some(Reading::Deal(cards)) => deal(ui, r, current, cards, &mut self.card),
            Some(Reading::End(out)) => {
                table::outcome(ui, r, node, out);
                None
            }
            None => {
                let info = self.error.as_deref().unwrap_or("Reading this line…");
                paragraph(ui, r, info, MUTED);
                readout(ui, r, "loading", || info.to_string());
                if self.error.is_some()
                    && button(
                        ui,
                        rect(r.left(), r.top() + 92., 135., 39.),
                        "Retry reading",
                        Some(MINT),
                    )
                {
                    self.refresh(ui);
                }
                return false;
            }
        };
        if let Some(next) = next {
            self.history.push(next);
            self.refresh(ui);
        }
        false
    }
}

fn deal(ui: &mut Ui, r: Rect, current: &Step, deck: &CardsLeft, card: &mut String) -> Option<Step> {
    let street = if current.board.len() == 3 {
        "turn"
    } else {
        "river"
    };
    let x = r.left();
    let y = r.top();
    let title = format!("Choose the {street}");
    heading(ui, pos2(x, y + 18.), &title, 24., TEXT);
    let note = match deck.reach {
        None => "No hands fit these cards. Go back and choose another card.".to_owned(),
        Some(0.) => {
            "Nobody takes this line in the strategy. You can still try a legal card.".to_owned()
        }
        Some(_) => format!(
            "{} different cards fit. Each player’s range affects the odds, even after a fold.",
            deck.next.len()
        ),
    };
    paragraph(ui, rect(x, y + 56., r.width(), 57.), &note, MUTED);
    readout(ui, r.with_max_y(y + 114.), "deck", || {
        format!("{title}. {note}")
    });
    if deck.next.is_empty() {
        return None;
    }
    let field = rect(x, y + 149., 148., 42.);
    label(ui, field.min - vec2(0., 14.), "Card", 14., MUTED);
    fields::named_input(ui, field, "Next card", "Next card", card, false);
    let pick = parse_card(card.trim())
        .ok()
        .and_then(|v| deck.next.iter().find(|c| c.card == v));
    let hint = if let Some(c) = pick {
        c.probability.map_or_else(
            || "No odds on this line".into(),
            |p| format!("{:.2}% chance", 100. * p),
        )
    } else if card.trim().is_empty() {
        format!("Try a card like {}", card_name(deck.next[0].card))
    } else {
        "Pick a different card. It must fit all three ranges.".into()
    };
    label(ui, pos2(x, y + 227.), &hint, 15., MUTED);
    readout(ui, rect(x, y + 209., r.width(), 34.), "odds", || {
        hint.clone()
    });
    if let Some(c) = pick
        && button(
            ui,
            rect(x + 164., field.top(), 124., field.height()),
            "Deal card",
            Some(MINT),
        )
    {
        let mut board = current.board.clone();
        board.push(c.card);
        return Some(Step {
            id: current.id,
            board,
            label: format!("Dealt {}", card_name(c.card)),
        });
    }
    None
}
