use super::*;
use wsolver::table::streets::Size;

#[derive(Default)]
pub(super) struct Panel {
    text: String,
    board: bool,
    review: Option<Result<felt::Snapshot, String>>,
}

pub(super) fn decode(s: &str) -> Result<felt::Snapshot, String> {
    let d = FlopStudy::from_json(s.as_bytes())?;
    for street in [&d.source.rounds[0].levels, &d.turn, &d.river] {
        if !matches!(street.first(), Some(l) if l.overrides.is_empty() && (1..=3).contains(&l.common.len()) && l.common.iter().all(|s|matches!(s,Size::Pot(_)|Size::AllIn)))
        {
            return Err("Use one to three shared bet sizes on each street. Choose pot percentages or all-in.".into());
        }
        if street.len() > 2
            || street.get(1).is_some_and(|l| {
                !l.overrides.is_empty()
                    || !(1..=2).contains(&l.common.len())
                    || l.common
                        .iter()
                        .any(|s| !matches!(s, Size::Times(_) | Size::Pot(_) | Size::AllIn))
            })
        {
            return Err("Use at most one raise per street with one or two shared choices. Choose a multiple of the bet, a pot percentage or all-in.".into());
        }
    }
    felt::Snapshot::new(d)
}

fn board_setup(text: &str) -> Result<felt::Snapshot, String> {
    use wsolver::table::external::board::BoardStudy;
    let board = BoardStudy::from_json(text.as_bytes())?;
    felt::Snapshot::new(FlopStudy::half_pot(board, vec![])?)
}

impl Panel {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
    ) -> Option<Option<felt::Snapshot>> {
        heading(
            ui,
            head.left_center(),
            if self.board {
                "Start from a board study"
            } else {
                "Open flop setup"
            },
            22.,
            TEXT,
        );
        if button(ui, head.with_min_x(head.right() - 140.), "Cancel", None) || key(ui, Key::Escape)
        {
            return Some(None);
        }
        if let Some(Ok(snap)) = &self.review {
            let (a, summary) = setup::describe(ui, area, snap);
            let foot = a.with_min_y(a.bottom() - 42.);
            let before = snap.setup.source.preflop.schedule.opening.max_memory_mb;
            let msg = if self.board {
                format!(
                    "Preflop limit   ·   {before} MiB. Keep the preflop line and flop. Reset later cards and actions. Start with half-pot bets on all streets. Opening replaces the current setup."
                )
            } else {
                format!(
                    "Preflop limit   ·   {before} MiB. Opening replaces the current setup. You can check the cost before solving."
                )
            };
            paragraph(
                ui,
                rect(a.left(), a.top() + 322., a.width(), 84.),
                &msg,
                MUTED,
            );
            readout(ui, a, "Review flop", || format!("{summary}. {msg}"));
            if button(ui, foot.with_max_x(a.center().x - 5.), "Edit text", None) || key(ui, Key::E)
            {
                self.review = None;
                ui.ctx().request_discard("Edit before opening");
            } else if button(
                ui,
                foot.with_min_x(a.center().x + 5.),
                "Open flop",
                Some(MINT),
            ) || key(ui, Key::Enter)
            {
                return Some(self.review.take()?.ok());
            }
            return None;
        }
        if button(
            ui,
            rect(head.right() - 382., head.top(), 232., head.height()),
            if self.board {
                "Use flop text"
            } else {
                "Use board text"
            },
            None,
        ) {
            self.board = !self.board;
            self.review = None;
            ui.ctx().request_discard("Change input type");
        }
        panel(ui, area);
        let a = area.shrink(23.);
        let foot = a.with_min_y(a.bottom() - 42.);
        heading(
            ui,
            a.left_top() + vec2(0., 14.),
            if self.board {
                "Paste the text from Copy board setup"
            } else {
                "Paste the text from Copy setup"
            },
            20.,
            TEXT,
        );
        let r = a.with_min_y(a.top() + 48.).with_max_y(foot.top() - 83.);
        if crate::desktop::fields::document(ui, r, "Flop setup text", &mut self.text) {
            self.review = None;
        }
        let (note, color) = match &self.review {
            Some(Err(e)) => (e.as_str(), CORAL),
            _ if self.board => (
                "From Deep preflop, use Copy board setup after reaching a flop with two players left. Start fresh from that flop with all possible turns. Check memory before solving.",
                MUTED,
            ),
            _ => (
                "Check the cards and settings before opening. Everything stays on this Mac.",
                MUTED,
            ),
        };
        paragraph(
            ui,
            rect(a.left(), r.bottom() + 13., a.width(), 65.),
            note,
            color,
        );
        readout(ui, a, "Setup status", || note.to_owned());
        if button(
            ui,
            foot.with_min_x(foot.right() - 211.),
            "Check setup",
            Some(MINT),
        ) {
            self.review = Some(if self.board {
                board_setup(&self.text)
            } else {
                decode(&self.text)
            });
            ui.ctx().request_discard("Check flop setup");
        } else if !self.text.is_empty()
            && button(ui, foot.with_max_x(foot.left() + 118.), "Clear", None)
        {
            self.text.clear();
            self.review = None;
            ui.ctx().request_discard("Clear pasted text");
        }
        None
    }
}
