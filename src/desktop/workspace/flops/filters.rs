use super::SAMPLE;
use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
use wsolver::reports::flops::{Catalog, Flop, Pairing, Suits};

const PAIRS: [&str; 4] = ["Any", "Unpaired", "Pair", "Trips"];
const SUITS: [&str; 4] = ["Any", "Rainbow", "Two-tone", "Monotone"];
const HIGH: [&str; 14] = [
    "Any", "A", "K", "Q", "J", "T", "9", "8", "7", "6", "5", "4", "3", "2",
];

fn texture_indices(f: &Flop) -> (usize, usize) {
    let pair = match f.pairing {
        Pairing::Unpaired => 1,
        Pairing::Pair => 2,
        Pairing::Trips => 3,
    };
    let suits = match f.suits {
        Suits::Rainbow => 1,
        Suits::TwoTone => 2,
        Suits::Monotone => 3,
    };
    (pair, suits)
}
pub fn texture(f: &Flop) -> (&'static str, &'static str) {
    let (pair, suits) = texture_indices(f);
    (PAIRS[pair], SUITS[suits])
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct Filters {
    query: String,
    pair: usize,
    suits: usize,
    high: usize,
    connected: usize,
}

#[derive(Default)]
pub(super) struct Hits {
    pub ids: Vec<usize>,
    pub coverage: f64,
    pub blocked: usize,
    pub error: Option<String>,
}

impl Filters {
    pub fn apply(&self, catalog: &Catalog) -> Hits {
        let mut hits = Hits::default();
        let cards = match parse_board(&self.query) {
            Ok(c)
                if self.query.len() <= 48
                    && c.len() <= 3
                    && (!c.is_empty() || self.query.trim().is_empty()) =>
            {
                c
            }
            _ => {
                hits.error = Some("Enter up to three distinct cards, like As 2c 3c.".into());
                return hits;
            }
        };
        for (i, f) in catalog.boards.iter().enumerate() {
            let (pair, suits) = texture_indices(f);
            if (self.pair == 0 || self.pair == pair)
                && (self.suits == 0 || self.suits == suits)
                && (self.high == 0 || self.high == 13 - f.high_rank as usize)
                && (self.connected == 0 || self.connected == f.connected as usize)
                && cards.iter().all(|c| f.cards.contains(c))
            {
                hits.ids.push(i);
                hits.coverage += f.probability;
                hits.blocked += usize::from(f.mass == 0.);
            }
        }
        // Pin the example without disturbing the catalog's stable physical IDs.
        if *self == Self::default() {
            for (i, text) in SAMPLE.into_iter().enumerate() {
                let cards = parse_board(text).unwrap();
                let matches = |&j: &usize| catalog.boards[j].cards == cards[..];
                let pos = hits.ids.iter().position(matches).unwrap();
                let id = hits.ids.remove(pos);
                hits.ids.insert(i, id);
            }
        }
        hits
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let prev = self.clone();
        let x = r.left();
        let mut y = r.top() + 11.;
        let extra = ((r.height() - 358.) / 5.).clamp(0., 19.);
        heading(ui, pos2(x, y), "Browse filters", 17., TEXT);
        if button(ui, rect(r.right() - 62., y - 12., 62., 25.), "Reset", None) {
            *self = Self::default();
        }
        let field = rect(x, y + 19., r.width(), 32.);
        ui.painter().rect_filled(field, 7, WELL);
        let edit = ui.put(
            field.shrink2(vec2(8., 4.)),
            TextEdit::singleline(&mut self.query)
                .font(FontId::proportional(14.))
                .align(Align2::LEFT_CENTER)
                .frame(Frame::NONE)
                .hint_text("Find cards, e.g. As 2c 3c")
                .char_limit(49)
                .id_salt("flop query"),
        );
        outline(ui, field, 7, if edit.has_focus() { MINT } else { LINE });
        y += 69. + extra;
        let mut options = |title: &str, names: &[&str], n: usize, value: &mut usize| {
            label(ui, pos2(x, y), title, 13., MUTED);
            let w = (r.width() + 4.) / n as f32;
            for (i, name) in names.iter().enumerate() {
                let left = x + (i % n) as f32 * w;
                let top = y + 12. + (i / n) as f32 * 32.;
                let cell = rect(left, top, w - 4., 28.);
                let b = hit(ui, cell, (title, i));
                let on = *value == i;
                let fill = if on { rgb(27, 66, 69) } else { WELL };
                ui.painter().rect_filled(cell, 6, fill);
                if b.hovered() || b.has_focus() || on {
                    outline(ui, cell, 6, if on { rgb(43, 114, 110) } else { MINT });
                }
                let color = if on { MINT } else { TEXT };
                ui.painter()
                    .text(cell.center(), Align2::CENTER_CENTER, name, bold(12.), color);
                if b.clicked() {
                    *value = i;
                }
            }
            y += 61. + extra + if names.len() > n { 32. } else { 0. };
        };
        options("Pairing", &PAIRS, 4, &mut self.pair);
        options("Suit pattern", &SUITS, 4, &mut self.suits);
        options("Highest card", &HIGH, 7, &mut self.high);
        let ranks = ["Any", "1", "2", "3"];
        options(
            "Distinct ranks in one straight",
            &ranks,
            4,
            &mut self.connected,
        );
        let hint = "Best five-rank window, including A–5.";
        label(ui, pos2(x, y - 5. - extra), hint, 12., MUTED);
        *self != prev
    }
}
