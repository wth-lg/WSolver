use super::*;
use chop_solver::cards::{Card, rank, rank_char, suit};

#[derive(Default)]
pub(super) struct Filter {
    query: String,
    pub matches: Vec<usize>,
}

fn suit_letters(query: &str) -> String {
    query
        .chars()
        .filter(|&c| !matches!(c, '\u{fe0e}' | '\u{fe0f}'))
        .map(|c| match c {
            '♣' => 'c',
            '♦' => 'd',
            '♥' => 'h',
            '♠' => 's',
            _ => c,
        })
        .collect()
}

fn normalized(query: &str) -> String {
    query
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect::<String>()
        .replace("10", "t")
}

fn matches([a, b]: [Card; 2], key: &[u8]) -> bool {
    let pair = |c: Card| {
        [
            rank_char(rank(c)).to_ascii_lowercase() as u8,
            b"cdhs"[suit(c) as usize],
        ]
    };
    let [x, y] = [a, b].map(pair);
    let ranks = |u, v| [u, v] == [x[0], y[0]] || [v, u] == [x[0], y[0]];
    match *key {
        [] => true,
        [r] => x[0] == r || y[0] == r,
        [u, v] => ranks(u, v) || x == [u, v] || y == [u, v],
        [u, v, z] => u != v && ranks(u, v) && z == if x[1] == y[1] { b's' } else { b'o' },
        [u, v, w, z] => [[u, v], [w, z]] == [x, y] || [[u, v], [w, z]] == [y, x],
        _ => false,
    }
}

impl Filter {
    pub fn update(&mut self, pair: &Pair) {
        let key = normalized(&self.query);
        self.matches.clear();
        if self.query.chars().count() >= 32 {
            return;
        }
        self.matches
            .extend(pair.changes.iter().enumerate().filter_map(|(i, change)| {
                let cards = pair.openings[0].rows.live[change.row].1;
                matches(cards, key.as_bytes()).then_some(i)
            }));
    }

    pub fn field(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let id = ui.make_persistent_id("Find opening hand");
        let edit = TextEdit::singleline(&mut self.query)
            .id(id)
            .char_limit(32)
            .hint_text("Hand or class, e.g. KQs")
            .align(Align2::LEFT_CENTER)
            .min_size(vec2(0., r.height()));
        let response = ui.put(r.with_max_x(r.right() - 68.), edit);
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label("Find opening hand"));
        if button(ui, r.with_min_x(r.right() - 60.), "Clear", None) {
            self.query.clear();
            ui.ctx().request_discard("Clear hand search");
            return true;
        }
        if response.changed() && !self.query.is_ascii() {
            self.query = suit_letters(&self.query);
            ui.ctx().request_discard("Show pasted suit letters");
        }
        response.changed()
    }

    pub fn same_class(&mut self, ui: &Ui, r: Rect, pair: &Pair, index: usize) -> Option<usize> {
        let cards = pair.openings[0].rows.live[pair.changes[index].row].1;
        let group = class(class_index(cards));
        let same = normalized(&self.query).eq_ignore_ascii_case(&group);
        let label = if same {
            "All hands".into()
        } else {
            format!("Show {group}")
        };
        if button(ui, r, &label, None) {
            self.query = if same { String::new() } else { group };
            self.update(pair);
            ui.ctx().request_discard("Change class filter");
            self.matches.iter().position(|&i| i == index)
        } else {
            None
        }
    }
}
