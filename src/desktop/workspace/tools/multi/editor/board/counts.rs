use super::*;
use chop_solver::equity::combo_cards;
use wsolver::three::physical::range::{Weights, read};

pub struct Stats {
    pub total: usize,
    pub live: usize,
    pub mass: f64,
    blocked: [usize; 52],
}

impl Stats {
    pub fn new(hands: &Weights, cards: &[Card]) -> Self {
        let mut row = Self {
            total: 0,
            live: 0,
            mass: 0.,
            blocked: [0; 52],
        };
        for (i, &w) in hands.iter().enumerate() {
            if w <= 0. {
                continue;
            }
            row.total += 1;
            let pair = combo_cards(i);
            if pair.iter().all(|c| !cards.contains(c)) {
                row.live += 1;
                row.mass += f64::from(w);
                for c in pair {
                    row.blocked[c as usize] += 1;
                }
            }
        }
        row
    }

    fn with(&self, extra: Option<Card>) -> usize {
        self.live - extra.map_or(0, |c| self.blocked[c as usize])
    }
}

pub(super) struct Panel {
    hands: [Option<Box<Weights>>; 3],
    held: Option<Vec<Card>>,
    rows: [Option<Stats>; 3],
    flop: bool,
    turn: bool,
}

impl Panel {
    pub fn new(s: &Study) -> Self {
        Self {
            hands: s
                .ranges
                .each_ref()
                .map(|text| read(text).ok().map(Box::new)),
            held: None,
            rows: [None, None, None],
            flop: !s.flop.is_empty(),
            turn: !s.turn.is_empty(),
        }
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        cards: &[Card],
        replace: Option<usize>,
        candidate: Option<Card>,
    ) {
        // Leave the old card out when previewing a replacement. Each new
        // candidate then costs one lookup per seat, including cards recovered.
        let mut base = cards.to_vec();
        let old = replace.map(|i| base.remove(i));
        if self.held.as_ref() != Some(&base) {
            self.rows = self
                .hands
                .each_ref()
                .map(|w| w.as_deref().map(|w| Stats::new(w, &base)));
            self.held = Some(base);
        }
        let x = r.left();
        let y = r.top();
        let end = r.right();
        let mid = end - 99.;
        let p = ui.painter();
        p.hline(r.x_range(), y, Stroke::new(1., LINE));
        heading(ui, pos2(x, y + 24.), "Hands", 15., TEXT);
        right(ui, pos2(mid, y + 24.), "Left / start", 13., MUTED);
        right(
            ui,
            pos2(end, y + 24.),
            candidate.map_or_else(|| "Blocked".into(), |c| format!("With {}", card_name(c))),
            13.,
            if candidate.is_some() { BLUE } else { MUTED },
        );
        let mut alert = None;
        for (i, row) in self.rows.iter().enumerate() {
            let n = i + 1;
            let y = y + 57. + i as f32 * 36.;
            let line = rect(x, y - 15., r.width(), 31.);
            label(ui, pos2(x, y), format!("Seat {n}"), 14., TEXT);
            let Some(data) = row.as_ref().filter(|d| d.total > 0) else {
                right(ui, pos2(end, y), "Check range", 14., GOLD);
                readout(ui, line, ("seat removal", i), || {
                    format!("Seat {n}. Check range.")
                });
                alert = Some("Check the marked range in Full text.");
                continue;
            };
            let live = data.with(old);
            let total = data.total;
            let result = candidate.map_or(total - live, |c| data.with(Some(c)));
            let impact = if live == 0 {
                alert = Some("The board blocks an entire range. Change a card or edit that seat.");
                CORAL
            } else {
                TEXT
            };
            let tint = if candidate.is_none() {
                MUTED
            } else if result == 0 {
                alert.get_or_insert("This card would block an entire range.");
                CORAL
            } else if result > live {
                MINT
            } else if result < live {
                GOLD
            } else {
                TEXT
            };
            right(ui, pos2(mid, y), format!("{live} / {total}"), 14., impact);
            right(ui, pos2(end, y), result, 14., tint);
            let meter = rect(x, y + 14., r.width(), 3.);
            let bar = |v| meter.with_max_x(x + r.width() * v as f32 / total as f32);
            p.rect_filled(meter, 2, WELL);
            p.rect_filled(bar(live), 2, MINT);
            if candidate.is_some() && live != result {
                p.rect_filled(
                    bar(live.max(result)).with_min_x(bar(live.min(result)).right()),
                    1,
                    if result > live { BLUE } else { GOLD },
                );
            }
            readout(ui, line, ("seat removal", i), || {
                let effect = candidate.map_or_else(
                    || format!("{result} blocked"),
                    |c| format!("{result} with {}", card_names(&[c])),
                );
                format!("Seat {n}. {live} of {total} hands left. {effect}.")
            });
        }
        let note = if cards.len() > 3 && self.flop || cards.len() > 4 && self.turn {
            "Using this setup removes earlier streets’ bet sizes."
        } else if candidate.is_some() {
            "Preview only. Check setup also checks conflicts between players."
        } else {
            "These counts exclude board cards. Check setup also checks the other players’ cards."
        };
        let msg = alert.unwrap_or(note);
        let foot = r.with_min_y(y + 161.);
        paragraph(ui, foot, msg, if alert.is_some() { GOLD } else { MUTED });
        readout(ui, foot, "seat removal help", || msg.into());
    }
}
