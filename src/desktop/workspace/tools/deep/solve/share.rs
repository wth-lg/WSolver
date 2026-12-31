pub(super) mod local;
use super::{
    Spot, amount, key,
    options::{Choices, name},
    seat,
};
use crate::desktop::{fields::document, paint::*};
use eframe::egui::*;
use wsolver::table::external::Study;

#[derive(Default)]
pub(super) struct Page {
    pub(super) load: Option<super::board::Open>,
    saved: Option<local::Shelf>,
    text: String,
    copied: bool,
    error: Option<String>,
}

pub(super) fn setup(spot: &Spot, prefs: Choices) -> Study {
    Study {
        game: spot.game.clone(),
        line: spot.line.clone(),
        schedule: prefs.schedule(spot),
    }
}

pub(super) fn unpack(study: Study) -> Result<(Spot, Choices), String> {
    study.validate()?;
    let g = &study.game;
    let n = g.stacks.len();
    if g.button != if n == 2 { 0 } else { n - 3 } || g.big_blind != 2 || g.small_blind != 1 {
        return Err("Use the standard button and blinds of 0.5 and 1 bb.".into());
    }
    if g.stacks.iter().any(|&v| v > 19999)
        || g.raises
            .iter()
            .any(|m| m.to.last().is_some_and(|&v| v > 19999) || m.to.is_empty() && !m.all_in)
    {
        return Err(
            "Use stacks and sizes up to 9999.5 bb, with a raise or all-in at each level.".into(),
        );
    }
    Ok((
        Spot {
            game: study.game,
            line: study.line,
        },
        Choices::loaded(study.schedule)?,
    ))
}

fn describe(spot: &Spot, prefs: Choices) -> String {
    let s = prefs.schedule(spot);
    let p = spot.pos();
    let n = spot.game.stacks.len();
    let who = p.actor().map_or("Hand complete", |i| seat(n, i));
    format!(
        "{n} seats   ·   Pot {} bb   ·   {who}\n{} moves   ·   {}   ·   {} batches\nEarlier play uses {} with {} batches per solve. {} workers, {} MiB.",
        amount(spot.pot(p)),
        spot.line.len(),
        name(s.reply_rule),
        s.reply_batches,
        name(s.opening.rule),
        s.opening.batches,
        s.opening.threads,
        s.opening.max_memory_mb
    )
}

impl Page {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        b: Rect,
        spot: &Spot,
        prefs: Choices,
    ) -> Option<Option<(Spot, Choices)>> {
        if let Some(saved) = &mut self.saved {
            if let Some(item) = saved.show(ui, head, b, spot, prefs) {
                if item.is_some() {
                    return Some(item);
                }
                self.saved = None;
                ui.ctx().request_discard("Review local preflop setup");
            }
            return None;
        }
        heading(ui, head.left_center(), "Preflop setups", 20., TEXT);
        if button(
            ui,
            rect(head.right() - 504., head.top(), 168., head.height()),
            "Open board",
            Some(BLUE),
        ) {
            self.load = Some(super::board::Open::default());
            ui.ctx().request_discard("Open a board setup");
            return None;
        }
        if button(
            ui,
            rect(head.right() - 327., head.top(), 166., head.height()),
            "Saved setups",
            Some(BLUE),
        ) {
            self.saved = Some(local::Shelf::new());
            ui.ctx().request_discard("Manage local preflop setups");
            return None;
        }
        if button(ui, head.with_min_x(head.right() - 152.), "Back", None) || key(ui, Key::Escape) {
            return Some(None);
        }
        let x = b.left() + b.width() * 0.435;
        let left = b.with_max_x(x - 6.);
        let right = b.with_min_x(x + 6.);
        panel(ui, left);
        panel(ui, right);
        let r = left.shrink(22.);
        let at = |y| r.min + vec2(0., y);
        let between = |y, z| r.with_min_y(at(y).y).with_max_y(at(z).y);
        heading(ui, at(11.), "Your current table", 19., TEXT);
        let brief = describe(spot, prefs);
        paragraph(ui, between(42., 168.), &brief, MINT);
        let tip = "Copy the public moves, stacks, sizes and solve options. Paste the text here later to rebuild the decision. Prices and cards stay out of the file.";
        paragraph(ui, between(177., 305.), tip, TEXT);
        let note = if spot.pos().actor().is_none() {
            "Go back one move to copy an unfinished decision."
        } else {
            if button(ui, between(318., 358.), "Copy setup", Some(MINT)) {
                match setup(spot, prefs).to_json() {
                    Ok(text) => {
                        ui.ctx().copy_text(text);
                        self.copied = true;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if self.copied {
                "Copied. Keep the text to reopen this spot."
            } else {
                "Auto counts and earlier rules reopen at their current values."
            }
        };
        paragraph(ui, r.with_min_y(at(376.).y), note, MUTED);
        readout(ui, r, "current setup", || format!("{brief}. {tip} {note}"));
        let r = right.shrink(22.);
        heading(ui, r.min + vec2(0., 11.), "Paste a setup", 19., TEXT);
        let hint = "Check the game below before changing tables.";
        label(ui, r.min + vec2(0., 43.), hint, 15., MUTED);
        let input = r.with_min_y(r.top() + 67.).with_max_y(r.bottom() - 203.);
        if document(ui, input, "Preflop setup text", &mut self.text) {
            self.error = None;
            if self.text.len() > Study::MAX_BYTES {
                self.text.clear();
                self.error = Some("Use a preflop setup no larger than 16 KiB.".into());
            }
        }
        let status = r.with_min_y(r.bottom() - 180.).with_max_y(r.bottom() - 56.);
        let check = if let Some(e) = &self.error {
            Err(e.clone())
        } else if self.text.is_empty() {
            Err("Paste the text from Copy setup. Your current study stays open until you choose Use setup.".into())
        } else {
            Study::from_json(self.text.as_bytes()).and_then(unpack)
        };
        let (msg, ink) = match check {
            Ok((next, choices)) => {
                if button(ui, r.with_min_y(r.bottom() - 40.), "Use setup", Some(MINT)) {
                    return Some(Some((next, choices)));
                }
                (describe(&next, choices), MINT)
            }
            Err(e) => (
                e,
                if self.error.is_some() || !self.text.is_empty() {
                    CORAL
                } else {
                    MUTED
                },
            ),
        };
        paragraph(ui, status, &msg, ink);
        readout(ui, status, "review setup", || format!("{hint} {msg}"));
        None
    }
}
