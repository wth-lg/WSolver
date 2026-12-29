use super::*;
use chop_solver::{cards::Card, equity::combo_cards};
use wsolver::three::physical::range::{self, Weights};

pub(super) enum Done {
    Close,
    Use(String),
}

pub(super) struct Sheet {
    pub seat: usize,
    value: String,
    board: String,
    status: Option<Result<String, String>>,
    copied: bool,
}

pub(super) fn counts(hands: &Weights, cards: &[Card]) -> (usize, usize) {
    let mut total = 0;
    let mut live = 0;
    for (i, &w) in hands.iter().enumerate() {
        if w > 0. {
            total += 1;
            if combo_cards(i).iter().all(|c| !cards.contains(c)) {
                live += 1;
            }
        }
    }
    (total, live)
}

impl Sheet {
    pub fn new(study: &Study, seat: usize) -> Self {
        Self {
            seat,
            value: study.ranges[seat].clone(),
            board: study.board.clone(),
            status: None,
            copied: false,
        }
    }

    fn analyze(&self) -> Result<String, String> {
        if self.value.len() > range::MAX_BYTES {
            return Err(format!(
                "{} bytes. Shorten this range to 16,384 bytes. Copy to keep the original before clearing.",
                self.value.len()
            ));
        }
        let weights = range::read(&self.value).map_err(|e| {
            if e.len() <= 110 && !e.contains(['\r', '\n']) {
                e
            } else {
                "Check each hand and separate entries with commas. Weights run from 0 to 1.".into()
            }
        })?;
        let board = (self.board.len() <= 64)
            .then(|| parse_board(&self.board).ok())
            .flatten()
            .filter(|c| (3..=5).contains(&c.len()));
        let (total, live) = counts(&weights, board.as_deref().unwrap_or_default());
        if total == 0 {
            return Err("Enter at least one hand with a positive weight. Try AA or a specific hand like AhKh.".into());
        }
        if board.is_none() {
            return Ok(format!(
                "{total} starting hands. Check the board in setup to see which hands remain."
            ));
        }
        if live == 0 {
            return Err(
                "The board blocks every hand. Include a hand that uses different cards.".into(),
            );
        }
        Ok(format!(
            "{total} starting   ·   {live} available   ·   {} blocked by the board",
            total - live
        ))
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect) -> Option<Done> {
        panel(ui, body);
        let r = body.shrink(20.);
        let x = r.left();
        let y = r.top();
        let b = r.bottom();
        let title = format!("Seat {} range text", self.seat + 1);
        heading(ui, pos2(x, y + 14.), &title, 22., TEXT);
        label(
            ui,
            pos2(x, y + 49.),
            "Separate hands with commas. Write AKs:0.5 for half weight or AhKh:0 to skip one hand.",
            14.,
            MUTED,
        );
        label(
            ui,
            pos2(x, y + 72.),
            "Later entries win. Try all, 22:0 to include everything except pocket twos.",
            14.,
            MUTED,
        );
        preview::board(ui, rect(r.right() - 260., y, 260., 85.), &self.board);
        let document = r.with_min_y(y + 102.).with_max_y(b - 95.);
        let first = self.status.is_none();
        let oversized = self.value.len() > fields::INLINE_BYTES;
        if fields::range_document(ui, document, &title, &mut self.value, first) || first {
            self.copied = false;
            if oversized && self.value.is_empty() {
                self.status = None;
                ui.ctx().request_discard("Focus cleared text");
                return None;
            }
            self.status = Some(self.analyze());
        }
        let status = self.status.as_ref().unwrap();
        let (message, color) = match status {
            Ok(s) => (s, MINT),
            Err(e) => (e, CORAL),
        };
        let detail = r.with_min_y(document.bottom() + 9.).with_max_y(b - 46.);
        paragraph(ui, detail, message, color);
        readout(ui, detail, "text status", || message.clone());
        let row = |left, width| rect(left, b - 40., width, 40.);
        if self.value.len() <= fields::INLINE_BYTES {
            if button(ui, row(x, 118.), "Copy text", None) {
                ui.ctx().copy_text(self.value.clone());
                self.copied = true;
            }
            if button(ui, row(x + 130., 118.), "Clear text", None) {
                self.value.clear();
                self.status = None;
                ui.ctx().request_discard("Clear range draft");
                return None;
            } else if self.copied {
                heading(ui, pos2(x + 266., b - 20.), "Copied", 14., MINT);
            }
        }
        if button(ui, row(r.right() - 272., 114.), "Cancel", None)
            || ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return Some(Done::Close);
        }
        if self.status.as_ref().is_some_and(Result::is_ok)
            && button(ui, row(r.right() - 146., 146.), "Use text", Some(MINT))
        {
            return Some(Done::Use(std::mem::take(&mut self.value)));
        }
        None
    }
}
