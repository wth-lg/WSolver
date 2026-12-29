use super::*;
use chop_solver::{
    cards::{Card, card_name},
    range::parse_range,
};

pub struct Weights {
    seat: Seat,
    draft: Setup,
    feedback: Option<Result<String, String>>,
}

impl Weights {
    pub fn new(seat: Seat, setup: &Setup) -> Self {
        Self {
            seat,
            draft: setup.clone(),
            feedback: None,
        }
    }

    pub fn close(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::unique(("weights opener", self.seat.label())), ()));
        ctx.request_repaint();
    }

    pub fn restore_focus(ui: &Ui, name: &str, id: Id) {
        let pending = Id::unique(("weights opener", name));
        if ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.data_mut(|d| d.remove_temp::<()>(pending).is_some())
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
    }

    pub fn apply(&mut self, setup: &mut Setup) {
        *self.seat.text(setup) = std::mem::take(self.seat.text(&mut self.draft));
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        if ui.is_sizing_pass() {
            return false;
        }
        let x = r.left();
        let y = r.top();
        let board = self.draft.cards();
        let cards = match &board {
            Ok(cards) => cards
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join("  "),
            Err(_) => "Check board in setup".into(),
        };
        heading(ui, pos2(x, y + 15.), "Edit weights", 24., TEXT);
        heading(ui, pos2(x + 170., y + 16.), self.seat.label(), 16., MINT);
        right(ui, pos2(r.right(), y + 16.), cards, 17., TEXT);
        label(
            ui,
            pos2(x, y + 52.),
            "Separate hands with commas. Weights run from 0 to 1. For example, AhKh:0.5 gives that hand half weight.",
            14.,
            MUTED,
        );

        let area = r.with_min_y(y + 78.).with_max_y(r.bottom() - 110.);
        let changed = edit(
            ui,
            area,
            self.seat.label(),
            self.seat.text(&mut self.draft),
            Input::Weights {
                first: self.feedback.is_none(),
            },
        );
        if changed || self.feedback.is_none() {
            self.feedback = Some(self.validate(board.as_deref().ok()));
        }
        let status = r
            .with_min_y(area.bottom() + 14.)
            .with_max_y(r.bottom() - 59.);
        match self.feedback.as_ref().unwrap() {
            Ok(message) => {
                paragraph(ui, status, message, MINT);
                true
            }
            Err(error) => {
                paragraph(ui, status, error, CORAL);
                false
            }
        }
    }

    pub(in crate::desktop) fn counts(
        text: &str,
        board: Option<&[Card]>,
    ) -> Result<(usize, Option<usize>), String> {
        let hands = parse_range(text, &[])?;
        let live = board.map(|board| {
            hands
                .iter()
                .filter(|h| !board.iter().any(|&c| h.holds(c)))
                .count()
        });
        Ok((hands.len(), live))
    }

    fn validate(&mut self, board: Option<&[Card]>) -> Result<String, String> {
        self.draft.check_size()?;
        let text = self.seat.text(&mut self.draft);
        let (total, live) = Self::counts(text, board).map_err(|error| problem(text, error))?;
        if total == 0 {
            return Err("Enter at least one hand with a positive weight.".into());
        }
        let Some(live) = live else {
            return Ok(format!(
                "{total} combos before card removal. Check the board in setup."
            ));
        };
        if live == 0 {
            return Err(
                "The board blocks every hand. Add a hand that uses different cards.".into(),
            );
        }
        Ok(format!("{live} of {total} combos available on this board"))
    }
}

fn problem(text: &str, error: String) -> String {
    if text.len() > INLINE_BYTES {
        return "Invalid range above 32 KiB. Copy it, correct the hands and weights, then clear and paste again.".into();
    }
    let entry = text
        .split(',')
        .position(|item| parse_range(item, &[]).is_err())
        .map_or_else(|| "Range".to_owned(), |i| format!("Entry {}", i + 1));
    if error.len() <= 100 {
        format!("{entry}  ·  {error}")
    } else {
        format!("{entry}  ·  Separate hands with commas and use weights from 0 to 1.")
    }
}

// Space the columns in the galley so selection, copy and undo use the original bytes.
pub(super) fn layout(ui: &Ui, text: &str, font: &FontId, width: f32) -> text::LayoutJob {
    let advance = ui.fonts_mut(|f| f.glyph_width(font, '0'));
    let columns = (width / advance).floor() as usize;
    // Leave room for an exact hand, its decimal, a comma and a gap.
    let stride = columns / (columns / 21).max(1);
    let mut job = text::LayoutJob::default();
    job.wrap.max_width = width;
    job.wrap.break_anywhere = true;
    let mut format = TextFormat::simple(font.clone(), TEXT);
    format.line_height = Some(23.);
    let mut used = 0;
    let mut gap = 0;
    for token in text.split_inclusive([',', '\n']) {
        let len = token.chars().count();
        if used + gap + len > columns && used != 0 {
            gap = columns;
            used = 0;
        } else {
            used += gap;
        }
        let space = gap as f32 * advance;
        if let Some(colon) = token.find(':') {
            format.color = MINT;
            job.append(&token[..colon], space, format.clone());
            format.color = TEXT;
            job.append(&token[colon..], 0., format.clone());
        } else {
            job.append(token, space, format.clone());
        }
        used += len;
        gap = stride.saturating_sub(len).max(1);
        if token.ends_with('\n') {
            used = 0;
            gap = 0;
        }
    }
    job
}
