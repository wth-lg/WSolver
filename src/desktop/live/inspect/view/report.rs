mod grid;

use super::super::report::{MAX_CARDS, Mix, Row, deck};
use super::*;

pub(in super::super) struct Report {
    pub(in super::super) cards: Vec<u8>,
    pub(in super::super) load: Option<Load<Vec<Row>>>,
    exact: bool,
    first: usize,
    grid: Option<grid::Grid>,
}

impl Report {
    pub(in super::super) fn new(current: u8) -> Self {
        Self {
            cards: vec![current],
            load: None,
            exact: false,
            first: 0,
            grid: None,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, p: &Position, d: &Decision, hand: [u8; 2]) {
        let (x, y) = (r.left(), r.top());
        let street = if p.board.len() == 4 { "Turn" } else { "River" };
        let title = format!("{street}   ·   {} to act", SEAT[d.player]);
        heading(ui, pos2(x, y + 20.), &title, 19., TEXT);
        readout(ui, rect(x, y, 202., 40.), "line actor", || title.clone());
        if self.grid.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::H)) {
            self.exact = !self.exact;
        }
        for (i, name) in ["Range", "This hand"].into_iter().enumerate() {
            let selected = self.exact == (i == 1);
            let b = keyed_button(
                ui,
                rect(x + 208. + i as f32 * 112., y, 104., 40.),
                name,
                selected.then_some(MINT),
                name,
            );
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, name));
            if b.clicked() {
                self.exact = i == 1;
            }
        }
        for (i, c) in hand.into_iter().enumerate() {
            card(ui, rect(x + 436. + i as f32 * 35., y, 30., 41.), c);
        }
        readout(ui, rect(x + 436., y, 70., 42.), "report hand", || {
            card_names(&hand)
        });
        let name = match self.load {
            None => "Show report",
            Some(Load::Waiting(_)) => "Cancel read",
            _ => "Change cards",
        };
        let b = keyed_button(
            ui,
            rect(r.right() - 154., y, 154., 40.),
            name,
            self.load.is_none().then_some(MINT),
            "report selection",
        );
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if b.clicked()
            || self.load.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::R))
        {
            b.request_focus();
            self.load = if self.load.is_some() {
                if let Some(grid) = self.grid.take() {
                    self.cards = grid.saved;
                }
                None
            } else {
                Some(Load::Waiting(None))
            };
            self.first = 0;
            ui.ctx().request_discard("Change line report selection");
            return;
        }
        match &self.load {
            None => self.choose(ui, r, &p.board),
            Some(Load::Waiting(_)) => message(
                ui,
                r.with_min_y(y + 75.),
                "Reading the measured strategy…",
                "Cancel read returns to card selection.",
            ),
            Some(Load::Done(Err(e))) => message(ui, r.with_min_y(y + 75.), "Report unavailable", e),
            Some(Load::Done(Ok(rows))) => {
                if let Some(grid) = &mut self.grid {
                    grid.show(
                        ui,
                        r,
                        (d, p.street[d.player]),
                        &self.cards,
                        rows,
                        usize::from(self.exact),
                    );
                } else if let Some(first) = self.table(ui, r, p, d, rows) {
                    self.first = first;
                    ui.ctx().request_discard("Page through moves");
                }
            }
        }
    }

    fn table(&self, ui: &Ui, r: Rect, p: &Position, d: &Decision, rows: &[Row]) -> Option<usize> {
        let (x, y) = (r.left(), r.top());
        let lens = usize::from(self.exact);
        let paid = p.street[d.player];
        let n = ((r.width() - 366.) / 157.).floor().max(1.) as usize;
        let end = (self.first + n).min(d.actions().len());
        let moves = &d.actions()[self.first..end];
        if d.actions().len() > n
            && button(
                ui,
                rect(r.right() - 154., y + 48., 154., 31.),
                "More moves",
                None,
            )
        {
            return Some(if end < d.actions().len() { end } else { 0 });
        }
        let summary = contrast(rows, &self.cards, lens, self.first, moves, paid);
        label(ui, pos2(x, y + 65.), &summary, 15., MINT);
        readout(
            ui,
            rect(x, y + 46., r.width() - 155., 36.),
            "report contrast",
            || summary.clone(),
        );
        for (name, dx) in [
            ("Card", 59.),
            ("Chance", 159.),
            ("Reach", 269.),
            ("Hands", 353.),
        ] {
            right(ui, pos2(x + dx, y + 111.), name, 14., MUTED);
        }
        let col = |i| x + 355. + (i + 1) as f32 * (r.width() - 360.) / moves.len() as f32;
        for (i, &a) in moves.iter().enumerate() {
            right(ui, pos2(col(i), y + 99.), action_name(a, paid), 15., TEXT);
            right(
                ui,
                pos2(col(i), y + 119.),
                format!("Add {} bb", chips(a.amount - paid)),
                13.,
                MUTED,
            );
        }
        let total = Row::total(rows, lens);
        for i in 0..=rows.len() {
            let cy = y + 155. + i as f32 * 38.;
            let area = rect(x, cy - 18., r.width(), 36.);
            let (odds, mix) = if let Some(row) = rows.get(i) {
                if i % 2 == 0 {
                    ui.painter().rect_filled(area, 6, WELL);
                }
                let c = self.cards[i];
                card(ui, rect(x + 5., cy - 16., 24., 32.), c);
                heading(
                    ui,
                    pos2(x + 36., cy),
                    card_name(c),
                    14.,
                    if i == 0 { MINT } else { TEXT },
                );
                (row.chance, row.mixes[lens])
            } else {
                ui.painter().rect_filled(area, 6, rgb(24, 57, 61));
                heading(ui, pos2(x + 5., cy), "Pooled", 15., MINT);
                (rows.iter().map(|row| row.chance).sum(), total)
            };
            right(ui, pos2(x + 159., cy), pct(odds), 15., TEXT);
            let mut text = format!(
                "{}. Chance {}. ",
                self.cards
                    .get(i)
                    .map_or_else(|| "Pooled".into(), |&c| card_names(&[c])),
                pct(odds)
            );
            if let Ok(m) = mix {
                right(ui, pos2(x + 269., cy), pct(m.reach()), 15., TEXT);
                right(ui, pos2(x + 353., cy), m.hands.to_string(), 15., TEXT);
                text += &format!("Reach {}. {} measured hands. ", pct(m.reach()), m.hands);
            }
            if let Some(why) = unavailable(mix, odds) {
                right(ui, pos2(r.right() - 6., cy), why, 14., GOLD);
                text += why;
            } else if let Ok(m) = mix {
                for (j, &a) in moves.iter().enumerate() {
                    let freq = chance(m.frequency(self.first + j).unwrap());
                    right(ui, pos2(col(j), cy), &freq, 16., MINT);
                    text += &format!(
                        "{}, add {} bb, {}. ",
                        action_name(a, paid),
                        chips(a.amount - paid),
                        freq
                    );
                }
            }
            readout(ui, area, ("line row", i), || text.clone());
        }
        let coverage = match total {
            Err(_) => "Coverage unknown. Only matching decisions can be pooled.".into(),
            Ok(m) if m.reach() == 0. => {
                "No selected card reaches this decision for this view.".into()
            }
            Ok(m) => format!(
                "Measured {} of reach   ·   Untrained {} excluded   ·   Cards {}",
                chance(m.measured / m.reach()),
                chance(m.fallback / m.reach()),
                rows.len()
            ),
        };
        heading(ui, pos2(x, y + 351.), &coverage, 15., TEXT);
        let note = "Chance uses both ranges just before the deal. Reach is the share of all starts with this card, line and hand filter. Each measured hand counts once per card, weighted by reach.";
        paragraph(ui, r.with_min_y(y + 373.), note, MUTED);
        readout(ui, r.with_min_y(y + 337.), "line coverage", || {
            format!("{coverage}. {note}")
        });
        None
    }

    fn choose(&mut self, ui: &Ui, r: Rect, board: &[u8]) {
        let title = format!(
            "{} of 4 cards   ·   {} stays selected",
            self.cards.len(),
            card_name(self.cards[0])
        );
        message(
            ui,
            r.with_min_y(r.top() + 67.).with_max_y(r.top() + 146.),
            &title,
            "Pick up to three more cards. Press R to show your picks or A to compare every card.",
        );
        let all = if board.len() == 4 {
            "All 49 turns"
        } else {
            "All 48 rivers"
        };
        if button(
            ui,
            rect(r.right() - 154., r.top() + 62., 154., 40.),
            all,
            Some(BLUE),
        ) || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::A))
        {
            self.grid = Some(grid::Grid::new(std::mem::replace(
                &mut self.cards,
                deck(board),
            )));
            self.load = Some(Load::Waiting(None));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("report selection")));
            ui.ctx().request_discard("Read all cards");
            return;
        }
        let w = r.width() / 13.;
        let h = ((r.height() - 158.) / 4.).min(70.);
        for suit in 0..4 {
            for rank in (0..13).rev() {
                let c = rank * 4 + suit;
                let tile = rect(
                    r.left() + f32::from(12 - rank) * w,
                    r.top() + 158. + f32::from(suit) * h,
                    w - 5.,
                    h - 7.,
                );
                let index = self.cards.iter().position(|&x| x == c);
                if index == Some(0) {
                    card(ui, Rect::from_center_size(tile.center(), vec2(32., 43.)), c);
                } else if board.contains(&c) || (self.cards.len() == MAX_CARDS && index.is_none()) {
                    ui.painter().text(
                        tile.center(),
                        Align2::CENTER_CENTER,
                        card_name(c),
                        bold(14.),
                        MUTED,
                    );
                } else {
                    let b = keyed_button(
                        ui,
                        tile,
                        &card_name(c),
                        index.map(|_| MINT),
                        ("line card", c),
                    );
                    b.widget_info(|| {
                        WidgetInfo::selected(
                            Role::CheckBox,
                            true,
                            index.is_some(),
                            card_names(&[c]),
                        )
                    });
                    if b.clicked() {
                        if let Some(i) = index {
                            self.cards.remove(i);
                        } else {
                            self.cards.push(c);
                        }
                        ui.ctx().request_discard("Pick a comparison card");
                        return;
                    }
                }
            }
        }
    }
}

fn unavailable(mix: Result<Mix, &'static str>, odds: f64) -> Option<&'static str> {
    match mix {
        Err(e) => Some(e),
        Ok(_) if odds == 0. => Some("Blocked by all hands"),
        Ok(m) if m.reach() == 0. => Some(m.empty.unwrap_or("Not reached")),
        Ok(m) if m.measured == 0. => Some("Untrained mix"),
        Ok(_) => None,
    }
}

fn pct(p: f64) -> String {
    super::super::super::view::percent(p * 100.)
}

fn contrast(
    rows: &[Row],
    cards: &[u8],
    lens: usize,
    start: usize,
    moves: &[Action],
    paid: f32,
) -> String {
    let mut best = None;
    let mut compared = false;
    for (i, &a) in moves.iter().enumerate() {
        let mut values = rows
            .iter()
            .zip(cards)
            .filter_map(|(row, &c)| Some((row.mixes[lens].ok()?.frequency(start + i)?, c)));
        if let Some(first) = values.next() {
            let mut low = first;
            let mut high = first;
            for pair in values {
                compared = true;
                if pair.0 < low.0 {
                    low = pair;
                }
                if pair.0 > high.0 {
                    high = pair;
                }
            }
            let delta = high.0 - low.0;
            if delta > 0. && best.is_none_or(|(d, _, _, _)| delta > d) {
                best = Some((delta, a, low.1, high.1));
            }
        }
    }
    match best {
        Some((delta, a, lo, hi)) => format!(
            "{} rises by {} percentage points from {} to {}.",
            action_name(a, paid),
            if delta < 0.0001 {
                "<0.01".into()
            } else {
                format!("{:.2}", delta * 100.)
            },
            card_name(lo),
            card_name(hi)
        ),
        None if compared => "These moves have the same mix on the measured cards.".into(),
        None => "Compare two or more cards with measured play.".into(),
    }
}
