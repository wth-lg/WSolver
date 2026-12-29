use super::*;
use chop_solver::cards::parse_board;

const PER_PAGE: usize = 3;

#[derive(Default)]
pub(super) struct Filter {
    query: String,
    terms: Terms,
    page: usize,
}

#[derive(Default)]
struct Terms {
    cards: Vec<u8>,
    words: Vec<String>,
}

fn suit_letters(text: &str) -> String {
    text.replace('♣', "c")
        .replace('♦', "d")
        .replace('♥', "h")
        .replace('♠', "s")
        .replace(['\u{FE0F}', '\u{FE0E}'], "")
}

impl Terms {
    fn parse(text: &str) -> Self {
        let mut terms = Self::default();
        for word in text.to_lowercase().split_whitespace() {
            match parse_board(&word.replace("10", "t")) {
                Ok(cards) if !cards.is_empty() => terms.cards.extend(cards),
                _ => terms.words.push(word.into()),
            }
        }
        terms
    }

    fn matches(&self, entry: &Entry) -> bool {
        if self.cards.is_empty() && self.words.is_empty() {
            return true;
        }
        let Ok(board) = parse_board(&entry.recipe.board) else {
            return false;
        };
        if !self.cards.iter().all(|c| board.contains(c)) {
            return false;
        }
        let street = match board.len() {
            3 => "flop",
            4 => "turn",
            _ => "river",
        };
        let words = suit_letters(&format!("{} {} {street}", entry.name, entry.tag)).to_lowercase();
        self.words.iter().all(|word| words.contains(word))
    }
}

impl Filter {
    pub fn visible(&mut self, ui: &mut Ui, origin: Pos2, entries: &[Entry]) -> Vec<usize> {
        let at = |x, y| origin + vec2(x, y);
        let area = |x, w| Rect::from_min_size(at(x, 24.), vec2(w, 34.));
        let count = format!("{} of {CAPACITY} saved", entries.len());
        right(ui, at(724., 8.), &count, 14., MUTED);
        if entries.is_empty() {
            *self = Self::default();
            return Vec::new();
        }
        label(
            ui,
            at(0., 8.),
            "Find by name, tag, street or cards  ·  Try river Ah",
            14.,
            MUTED,
        );
        let name = "Find setups";
        if fields::input(ui, area(0., 288.), name, &mut self.query, false) {
            self.page = 0;
            if self.query.len() <= 256 {
                let shown = suit_letters(&self.query);
                if shown != self.query {
                    self.query = shown;
                    ui.ctx()
                        .request_discard("Show pasted suits in editor notation");
                }
                self.terms = Terms::parse(&self.query);
            }
        }
        ui.ctx()
            .accesskit_node_builder(ui.make_persistent_id(name), |n| n.set_label(name));
        if !self.query.is_empty() && button(ui, area(299., 68.), "Clear", None) {
            *self = Self::default();
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
            ui.ctx().request_discard("Clear the setup search");
        }
        if self.query.len() > 256 {
            label(
                ui,
                at(0., 108.),
                "Use a shorter search or choose Clear.",
                16.,
                GOLD,
            );
            return Vec::new();
        }
        let matched: Vec<_> = entries
            .iter()
            .enumerate()
            .filter(|(_, s)| self.terms.matches(s))
            .map(|(i, _)| i)
            .collect();
        let total = matched.len();
        if total == 0 {
            heading(ui, at(0., 112.), "No matching setups", 19., TEXT);
            paragraph(
                ui,
                Rect::from_min_size(at(0., 139.), vec2(510., 80.)),
                "Try fewer words or cards. Clear shows all your setups again.",
                MUTED,
            );
            readout(ui, area(378., 146.), "matches", || {
                "No matching setups".into()
            });
            return Vec::new();
        }

        let last = (total - 1) / PER_PAGE;
        self.page = self.page.min(last);
        if self.page > 0 && button(ui, area(532., 96.), "Previous", None) {
            self.page -= 1;
            ui.ctx().request_discard("Previous setups");
        }
        if self.page < last && button(ui, area(638., 86.), "Next", None) {
            self.page += 1;
            ui.ctx().request_discard("More setups");
        }
        let start = self.page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);
        let position = if start + 1 == end {
            format!("{end} of {total}")
        } else {
            format!("{}–{end} of {total}", start + 1)
        };
        label(ui, at(391., 41.), &position, 15., TEXT);
        readout(ui, area(378., 146.), "matches", || {
            format!("{position} matching. {count}")
        });
        matched[start..end].to_vec()
    }
}
