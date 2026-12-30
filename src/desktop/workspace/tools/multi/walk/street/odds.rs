use super::*;
use wsolver::three::physical::StreetCard;
fn precise(p: f64) -> String {
    if p > 0. && p < 1e-8 {
        "<0.000001%".into()
    } else if p > 0. && p < 0.001 {
        crate::desktop::deal::percent(p)
    } else {
        crate::desktop::deal::frequency(p)
    }
}

/// A prompt to inspect rare events. No accuracy threshold is implied.
pub(super) fn rare(data: &StreetReport, row: &StreetCard) -> bool {
    data.reach.is_some_and(|p| p > 0. && p < 0.0001) || (row.reach > 0. && row.reach < 0.0001)
}

pub(super) struct Page {
    board: Vec<Card>,
    scope: String,
    moves: Vec<(String, Option<Card>)>,
    start: usize,
    numbers: [String; 4],
    explanation: String,
    warning: bool,
}
const ROWS: usize = 7;

impl Page {
    pub(super) fn new(
        report: &Report,
        history: &[Step],
        data: &StreetReport,
        row: &StreetCard,
    ) -> Self {
        let mut board = report.before.board.clone();
        board.push(row.card);
        let mut moves = Vec::new();
        let deal = if report.dealt == Some(row.card) {
            "Dealt"
        } else {
            "Try this card"
        };
        for pair in history.windows(2) {
            let [prev, next] = pair else { unreachable!() };
            if prev.board.len() == next.board.len() {
                moves.push((next.label.clone(), None));
            } else if next.board.len() == board.len() {
                moves.push((deal.into(), Some(row.card)));
            } else {
                moves.push(("Dealt".into(), next.board.last().copied()));
            }
        }
        if report.dealt.is_none() {
            moves.push((deal.into(), Some(row.card)))
        }
        let start = (moves.len().saturating_sub(1) / ROWS) * ROWS;
        let filter = report
            .filter
            .as_ref()
            .map_or_else(|| "All hands".into(), filter::Selection::label);
        let number = |p: Option<f64>| p.map_or_else(|| "—".into(), precise);
        let warning = rare(data, row);
        let nums = [
            precise(row.prior_probability),
            number(data.reach),
            precise(row.reach),
            number(row.probability),
        ];
        let mut explanation = match data.reach {
            Some(r) if r > 0. && row.reach > 0. => {
                let ratio = row.reach / r;
                if ratio < 0.01 {
                    "Players almost never take these actions with this card compared with other cards. Seeing these actions makes this card much less likely.".into()
                } else if ratio >= 1000. {
                    "These actions are at least 1,000 times as likely with this card as on average. Seeing them makes this card much more likely.".into()
                } else if (ratio - 1.).abs() < 0.0005 {
                    "These actions are about as likely with this card as on average. The chance of this card barely changes.".to_owned()
                } else {
                    let text = format!("{ratio:.3}");
                    format!(
                        "These actions are {text} times as likely with this card as on average. Multiply its starting chance by {text} to get its share of the line."
                    )
                }
            }
            Some(r) if r > 0. => {
                "These actions never happen on this card. Its chance on this line is zero.".into()
            }
            _ => "No deals take this line. The chance of a card given these actions is undefined."
                .into(),
        };
        if warning {
            explanation.push_str(" Fewer than 1 in 10,000 deals follow this line on this card or overall. Small changes in play can move these odds.");
        }
        Self {
            board,
            scope: filter,
            moves,
            start,
            numbers: nums,
            explanation,
            warning,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect) -> bool {
        panel(ui, r);
        let r = r.shrink(20.);
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 18.), "Why these odds?", 24., TEXT);
        label(ui, pos2(x, y + 48.), &self.scope, 15., MUTED);
        if button(
            ui,
            rect(r.right() - 146., y, 146., 39.),
            "Back to cards",
            None,
        ) {
            return true;
        }
        for (i, &c) in self.board.iter().enumerate() {
            let cx = r.center().x + (i as f32 - self.board.len() as f32 / 2.) * 45.;
            card(ui, rect(cx, y, 39., 54.), c);
        }
        readout(ui, rect(x, y, r.width() - 158., 62.), "odds scope", || {
            format!(
                "Why these odds? {}. Board {}",
                self.scope,
                card_names(&self.board)
            )
        });
        let left = rect(x, y + 75., (r.width() * 0.34).min(390.), r.height() - 75.);
        self.list(ui, left);
        let b = r.with_min_x(left.right() + 25.).with_min_y(left.top());
        let h = ((b.height() - 106.) / 4.).min(94.);
        for (i, (label_text, caption)) in [
            (
                "Card before betting",
                "Based on the board and starting hands, including any filter.",
            ),
            (
                "This line across all cards",
                "How often these checks, bets, calls and folds happen together.",
            ),
            (
                "This line on the selected card",
                "How often the same actions happen when this card comes.",
            ),
            (
                "Card after these actions",
                "Of all deals taking this line, the share that have this card.",
            ),
        ]
        .iter()
        .enumerate()
        {
            let band = b
                .with_min_y(b.top() + i as f32 * h)
                .with_max_y(b.top() + (i + 1) as f32 * h - 7.);
            let value = &self.numbers[i];
            ui.painter()
                .rect_filled(band, 9, if i == 3 { rgb(24, 57, 61) } else { WELL });
            heading(
                ui,
                pos2(b.left() + 15., band.center().y - 13.),
                label_text,
                17.,
                TEXT,
            );
            right(
                ui,
                pos2(b.right() - 15., band.center().y - 13.),
                value,
                18.,
                if i == 3 { MINT } else { TEXT },
            );
            label(
                ui,
                pos2(b.left() + 15., band.center().y + 13.),
                caption,
                14.,
                MUTED,
            );
            readout(ui, band, ("odds step", i), || {
                format!("{label_text}   {value}. {caption}")
            });
        }
        let explain = b.with_min_y(b.top() + 4. * h + 6.);
        paragraph(
            ui,
            explain,
            &self.explanation,
            if self.warning { GOLD } else { TEXT },
        );
        readout(ui, explain, "reason", || self.explanation.clone());
        false
    }

    fn list(&mut self, ui: &Ui, r: Rect) {
        let pages = self.moves.len().div_ceil(ROWS);
        let title = if pages > 1 {
            format!("Betting line   {} of {pages}", self.start / ROWS + 1)
        } else {
            "Betting line".into()
        };
        heading(ui, pos2(r.left(), r.top() + 18.), &title, 19., TEXT);
        readout(ui, r.with_max_y(r.top() + 34.), "line title", || {
            title.clone()
        });
        let h = ((r.height() - 88.) / ROWS as f32).min(57.);
        for (i, (name, card)) in self.moves.iter().skip(self.start).take(ROWS).enumerate() {
            let b = rect(r.left(), r.top() + 42. + i as f32 * h, r.width(), h - 4.);
            let y = b.center().y;
            ui.painter().rect_filled(b, 8, WELL);
            let k = i + self.start + 1;
            label(ui, pos2(b.left() + 12., y), k.to_string(), 14., MUTED);
            label(
                ui,
                pos2(b.left() + 47., y),
                name,
                15.,
                if card.is_some() { MINT } else { TEXT },
            );
            let one = if let Some(c) = card {
                card_badge(
                    ui,
                    Rect::from_center_size(pos2(b.right() - 32., y), vec2(41., 24.)),
                    *c,
                );
                format!("{name} {}", card_names(&[*c]))
            } else {
                name.clone()
            };
            readout(ui, b, ("past move", i), || format!("{k}. {one}"));
        }
        let row = r.with_min_y(r.bottom() - 38.);
        if self.start > 0 && button(ui, row.with_max_x(row.center().x - 4.), "Previous", None) {
            self.start -= ROWS;
            ui.ctx().request_discard("See earlier bets");
        }
        if self.start + ROWS < self.moves.len()
            && button(ui, row.with_min_x(row.center().x + 4.), "Next", None)
        {
            self.start += ROWS;
            ui.ctx().request_discard("See later bets");
        }
    }
}
