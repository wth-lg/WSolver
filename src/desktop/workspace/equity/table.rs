//! The exact table shares Equity's single job slot, but keeps its own inputs.
use super::*;
use chop_solver::cards::{Card, card_name, parse_board};
use equity::multiway::{self, MAX_DEALS};

const COLORS: [Color32; 9] = [
    MINT,
    BLUE,
    GOLD,
    CORAL,
    rgb(193, 164, 255),
    rgb(144, 216, 120),
    rgb(255, 159, 212),
    rgb(114, 211, 248),
    rgb(236, 217, 139),
];

#[derive(Clone)]
pub(super) struct Draft {
    board: String,
    ranges: Vec<String>,
}

pub(super) struct Summary {
    estimate: multiway::Estimate,
    report: multiway::Report,
    cards: Vec<Option<[Card; 2]>>,
}

impl Draft {
    pub(super) fn preflop() -> Self {
        Self {
            board: String::new(),
            ranges: ["AcAh", "KcKs", "QdQs"].map(String::from).into(),
        }
    }

    fn turn() -> Self {
        Self {
            board: "Kd 3h Ad 6h".into(),
            ranges: ["AcAh,AsKh:0.5", "AcQs:0.5,KcQc", "QhQd,QsJd:0.25"]
                .map(String::from)
                .into(),
        }
    }

    // Check native byte limits before cloning a potentially large paste.
    pub(super) fn snapshot(&self) -> Result<Self, String> {
        if self.board.len() > 128 {
            return Err("Shorten the board to 128 bytes or less.".into());
        }
        for (i, text) in self.ranges.iter().enumerate() {
            if text.len() > 16 * 1024 {
                return Err(format!("Shorten seat {} to 16 KiB or less.", i + 1));
            }
        }
        Ok(self.clone())
    }

    pub(super) fn calculate(self, cancel: &AtomicBool) -> Result<Answer, String> {
        let ranges: Vec<_> = self.ranges.iter().map(String::as_str).collect();
        let cards = self.explicit_hands()?;
        let estimate = multiway::estimate(&self.board, &ranges)?;
        if estimate.candidate_deals > MAX_DEALS as u128 {
            return Err(format!(
                "{} candidate deals exceed the {} limit. Narrow the ranges to specific hands like AcAh. Adding board cards also reduces the work before the river.",
                count(estimate.candidate_deals),
                count(MAX_DEALS as u128)
            ));
        }
        let options = multiway::Options {
            max_deals: MAX_DEALS,
            ..Default::default()
        };
        let Some(report) = multiway::calculate(&self.board, &ranges, options, cancel)? else {
            return Ok(Answer::Cancelled);
        };
        Ok(Answer::Multiway(Summary {
            estimate,
            report,
            cards,
        }))
    }

    // Picture fixed hands and name specific conflicts. Only the engine can
    // decide whether overlapping ranges have a compatible assignment.
    fn explicit_hands(&self) -> Result<Vec<Option<[Card; 2]>>, String> {
        let board = parse_board(&self.board)?;
        let mut cards = Vec::new();
        let mut owners = [None; 52];
        for (i, text) in self.ranges.iter().enumerate() {
            let seat = i + 1;
            if text.trim().is_empty() {
                return Err(format!("Enter a hand or range for seat {seat}."));
            }
            let hand = text
                .split_once(':')
                .map_or(text.as_str(), |(h, _)| h)
                .trim();
            let exact: Option<[Card; 2]> = if !text.contains(',') && hand.len() == 4 {
                parse_board(hand).ok().and_then(|v| v.try_into().ok())
            } else {
                None
            };
            if let Some(pair) = exact {
                for card in pair {
                    if board.contains(&card) {
                        return Err(format!(
                            "Seat {seat} holds {} from the board. Change that hand or the board.",
                            card_name(card)
                        ));
                    }
                    if let Some(other) = owners[card as usize].replace(seat) {
                        return Err(format!(
                            "Seats {other} and {seat} both hold {}. Change one hand so they can play together.",
                            card_name(card)
                        ));
                    }
                }
            }
            cards.push(exact);
        }
        Ok(cards)
    }

    fn form(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let (x, y, w) = (r.left(), r.top(), r.width());
        label(ui, pos2(x, y + 129.), "Board", 14., TEXT);
        right(
            ui,
            pos2(r.right(), y + 129.),
            "Leave blank for preflop",
            13.,
            MUTED,
        );
        let mut edited = input(
            ui,
            rect(x, y + 145., w, 34.),
            "Board",
            &mut self.board,
            false,
        );
        let top = y + 190.;
        let n = self.ranges.len();
        heading(ui, pos2(x, top + 14.), format!("{n} seats"), 16., TEXT);
        if n > 2
            && button(
                ui,
                rect(r.right() - 199., top, 102., 28.),
                "Remove last",
                None,
            )
        {
            self.ranges.pop();
            edited = true;
        }
        if n < COLORS.len() && button(ui, rect(r.right() - 90., top, 90., 28.), "Add seat", None) {
            self.ranges.push(String::new());
            edited = true;
        }
        let first = top + 37.;
        let step = ((r.bottom() - first - 51.) / self.ranges.len() as f32).min(52.);
        for (i, range) in self.ranges.iter_mut().enumerate() {
            let row = rect(x, first + i as f32 * step, w, (step - 4.).min(40.));
            badge(ui, row.left_center() + vec2(13., 0.), i);
            edited |= input(
                ui,
                row.with_min_x(x + 34.),
                &format!("Seat {}", i + 1),
                range,
                false,
            );
        }
        let end = first + self.ranges.len() as f32 * step;
        if end + 76. < r.bottom() - 52. {
            paragraph(
                ui,
                rect(x, end + 7., w, 72.),
                "AcAh is one hand. AA includes every pair of aces. Separate hands with commas. In AA,AKs:0.5, suited ace-king has half weight.",
                MUTED,
            );
        }
        edited
    }
}

impl Calculator {
    pub(super) fn multiway(&mut self, ui: &mut Ui, setup: Rect, main: Rect) {
        panel(ui, main);
        let r = main.shrink(18.);
        let p = r.left_top();
        heading(ui, p + vec2(0., 17.), "Multiway Hold’em", 23., TEXT);
        right(ui, r.right_top() - vec2(283., -17.), "Examples", 14., MUTED);
        for (i, name) in ["AA vs KK vs QQ", "Weighted turn"].into_iter().enumerate() {
            if button(
                ui,
                rect(r.right() - 270. + i as f32 * 139., p.y, 131., 34.),
                name,
                None,
            ) {
                self.table = if i == 0 {
                    Draft::preflop()
                } else {
                    Draft::turn()
                };
                self.invalidate(true);
            }
        }
        label(
            ui,
            p + vec2(0., 53.),
            "Exact showdown   ·   One shared pot   ·   No betting, rake or side pots",
            14.,
            MUTED,
        );
        ui.painter()
            .hline(r.x_range(), p.y + 74., Stroke::new(1., LINE));

        if self.table.form(ui, setup) {
            self.invalidate(false);
        }
        let action = rect(setup.left(), setup.bottom() - 42., setup.width(), 42.);
        if self.busy() {
            if button(ui, action, "Cancel", None) {
                self.invalidate(false);
                self.result = Some(Ok(Answer::Cancelled));
            }
        } else {
            let title = if matches!(self.result, Some(Ok(Answer::Multiway(_)))) {
                "Recalculate"
            } else {
                "Calculate equity"
            };
            if button(ui, action, title, Some(MINT)) {
                self.invalidate(true);
            }
        }
        self.poll(ui.ctx());
        let body = r.with_min_y(p.y + 88.);
        if let Some(Ok(Answer::Multiway(data))) = &self.result {
            data.show(ui, body);
            return;
        }
        let (title, note, color) = match &self.result {
            Some(Ok(Answer::Cancelled)) => {
                ("Cancelled", "Calculate again when you’re ready.", GOLD)
            }
            Some(Err(message)) => ("Check this table", message.as_str(), CORAL),
            _ if self.requested => (
                "Waiting for the previous calculation",
                "Your latest inputs will run next.",
                MINT,
            ),
            _ if self.busy() => (
                "Counting legal deals…",
                "Checking each possible board. You can cancel at any time.",
                MINT,
            ),
            _ => (
                "Ready to compare",
                "Enter a hand or range for each seat. Leave the board blank or enter three to five cards, then choose Calculate equity.",
                TEXT,
            ),
        };
        let area = body
            .shrink2(vec2(24., 0.))
            .with_min_y(body.center().y - 90.);
        heading(ui, area.min, title, 22., color);
        paragraph(
            ui,
            area.with_min_y(area.top() + 37.)
                .with_max_y(area.top() + 145.),
            note.chars().take(260).collect::<String>(),
            TEXT,
        );
        paragraph(
            ui,
            area.with_min_y(area.top() + 160.),
            "Use one hand per seat in each deal. Cards cannot be shared. For a weighted range, enter AcAh,AsKh:0.5 to count AsKh half as often as AcAh.",
            MUTED,
        );
    }
}

fn badge(ui: &Ui, center: Pos2, i: usize) {
    ui.painter().circle_filled(center, 12., COLORS[i]);
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        (i + 1).to_string(),
        bold(14.),
        INK,
    );
}

fn count(value: u128) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i != 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn pct(p: f64) -> String {
    if p > 0. && p < 0.000001 {
        "<0.0001%".into()
    } else {
        format!("{:.4}%", p * 100.)
    }
}

impl Summary {
    fn show(&self, ui: &Ui, r: Rect) {
        let left = r.left();
        let right_edge = r.right();
        let n = self.report.players.len();
        let mut top = r.top();
        if r.height() >= 233. + 36. * n as f32 {
            heading(ui, pos2(left, top + 16.), "Share of the pot", 18., TEXT);
            if self.report.board.is_empty() {
                right(
                    ui,
                    pos2(right_edge, top + 16.),
                    "Before the flop",
                    15.,
                    MUTED,
                );
            }
            for (i, &c) in self.report.board.iter().rev().enumerate() {
                card(
                    ui,
                    rect(right_edge - 29. - i as f32 * 35., top - 2., 29., 38.),
                    c,
                );
            }
            let mut x = left;
            for (i, player) in self.report.players.iter().enumerate() {
                let w = player.equity() as f32 * r.width();
                ui.painter()
                    .rect_filled(rect(x, top + 52., w, 12.), 3, COLORS[i]);
                x += w;
            }
            top += 80.;
        }

        let equity = right_edge - 302.;
        let columns = [right_edge - 203., right_edge - 106., right_edge - 9.];
        label(ui, pos2(left + 7., top + 13.), "Seat", 14., MUTED);
        right(ui, pos2(equity, top + 13.), "Pot equity", 14., TEXT);
        for (x, name) in columns
            .into_iter()
            .zip(["Outright win", "Tie", "Split share"])
        {
            right(ui, pos2(x, top + 13.), name, 14., MUTED);
        }
        top += 30.;
        let step = ((r.bottom() - top - 123.) / n as f32).min(88.);
        for (i, player) in self.report.players.iter().enumerate() {
            let area = rect(left, top + i as f32 * step, r.width(), step - 4.);
            let y = area.center().y;
            ui.painter().rect_filled(area, 7, WELL);
            badge(ui, pos2(left + 20., y), i);
            if let Some(cards) = self.cards[i] {
                combo(ui, rect(left + 41., y - 13., 56., 26.), cards);
            } else {
                label(ui, pos2(left + 44., y), "Range", 14., TEXT);
            }
            let track = rect(left + 110., y - 4., equity - left - 223., 8.);
            ui.painter().rect_filled(track, 4, LINE);
            let value = player.equity();
            ui.painter().rect_filled(
                track.with_max_x(track.left() + track.width() * value as f32),
                4,
                COLORS[i],
            );
            ui.painter().text(
                pos2(equity, y),
                Align2::RIGHT_CENTER,
                pct(value),
                bold(if step > 50. { 18. } else { 16. }),
                COLORS[i],
            );
            for (x, value) in columns
                .into_iter()
                .zip([player.win, player.tie, player.tie_share])
            {
                right(ui, pos2(x, y), pct(value), 15., TEXT);
            }
        }
        let foot = r.bottom() - 83.;
        label(
            ui,
            pos2(left, foot - 23.),
            "Equity = wins + split share. In a three-way tie, each winner gets a third of the pot.",
            14.,
            MUTED,
        );
        ui.painter().hline(r.x_range(), foot, Stroke::new(1., LINE));
        for (i, (name, value)) in [
            ("Candidate deals", self.estimate.candidate_deals),
            ("Legal hand sets", self.report.legal_tuples as u128),
            ("Boards per set", self.estimate.boards_per_tuple as u128),
            ("Legal deals", self.report.deals as u128),
        ]
        .into_iter()
        .enumerate()
        {
            let x = left + r.width() * i as f32 / 4.;
            if i >= 2 {
                heading(
                    ui,
                    pos2(x - 30., foot + 40.),
                    if i == 2 { "×" } else { "=" },
                    17.,
                    MUTED,
                );
            }
            label(ui, pos2(x, foot + 20.), name, 13., MUTED);
            heading(
                ui,
                pos2(x, foot + 42.),
                count(value),
                17.,
                if i == 3 { MINT } else { TEXT },
            );
        }
        label(
            ui,
            pos2(left, foot + 72.),
            "Counts ignore weights. Board cards are removed first. Legal deals also exclude shared cards.",
            13.,
            MUTED,
        );
    }
}
