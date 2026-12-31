use super::*;
use std::collections::BTreeMap;
use wsolver::equity::features::{Category, Hand, describe};

pub(super) struct Guide {
    board: Vec<Card>,
    pair: [Card; 2],
    hand: Hand,
    groups: Vec<(Category, Vec<Card>)>,
    selected: usize,
    offset: usize,
}

fn rank(c: Category) -> &'static str {
    match c {
        Category::HighCard => "High card",
        Category::OnePair => "One pair",
        Category::TwoPair => "Two pair",
        Category::ThreeOfAKind => "Three of a kind",
        Category::Straight => "Straight",
        Category::Flush => "Flush",
        Category::FullHouse => "Full house",
        Category::FourOfAKind => "Four of a kind",
        Category::StraightFlush => "Straight flush",
    }
}

impl Guide {
    pub(super) fn new(board: &[Card], pair: [Card; 2]) -> Self {
        let hand = describe(board, pair).unwrap();
        let mut choices = BTreeMap::<_, Vec<_>>::new();
        if board.len() < 5 {
            let mut cards = board.to_vec();
            for c in (0..52).rev() {
                if board.contains(&c) || pair.contains(&c) {
                    continue;
                }
                cards.push(c);
                let next = describe(&cards, pair).unwrap();
                cards.pop();
                if next.category > hand.category {
                    choices.entry(next.category).or_default().push(c);
                }
            }
        }
        Self {
            board: board.to_vec(),
            pair,
            hand,
            groups: choices.into_iter().rev().collect(),
            selected: 0,
            offset: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        heading(ui, head.left_center(), "Read this hand", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 167.),
            "Back to prices",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let left = area.with_max_x(area.center().x - 6.);
        let second = area.with_min_x(area.center().x + 6.);
        panel(ui, left);
        panel(ui, second);
        let b = left.shrink(21.);
        let at = |y| b.min + vec2(0., y);
        let title = self.hand.label();
        heading(ui, at(13.), title, 20., MINT);
        label(ui, at(52.), "Board", 14., MUTED);
        label(ui, at(111.), "Your cards", 14., MUTED);
        let w = ((b.width() - 101.) / 5. - 6.).min(51.);
        for (y, cards) in [(52., self.board.as_slice()), (111., self.pair.as_slice())] {
            for (j, &c) in cards.iter().enumerate() {
                card_badge(
                    ui,
                    rect(
                        b.left() + 101. + j as f32 * (w + 6.),
                        b.top() + y - 17.,
                        w,
                        34.,
                    ),
                    c,
                );
            }
        }
        heading(ui, at(173.), "Best five cards", 18., TEXT);
        let w = ((b.width() - 44.) / 5.)
            .min((b.height() - 310.) / 1.4)
            .min(99.);
        for (j, &c) in self.hand.best_five.iter().enumerate() {
            let slot = rect(
                b.left() + 3. + j as f32 * (w + 9.),
                b.top() + 205.,
                w,
                w * 1.4,
            );
            card(ui, slot, c);
            if self.pair.contains(&c) {
                outline(ui, slot.expand(3.), 10, MINT);
            }
        }
        let note = match self.hand.hole_cards_used {
            0 => {
                "The board already makes your best hand. No private card makes it stronger. An opponent might still beat it."
            }
            1 => {
                "You need one private card for this hand. The outline shows which one. The other card stays out of your best five."
            }
            _ => {
                "Both of your private cards are in the best five. The outlines show where they fit."
            }
        };
        paragraph(ui, b.with_min_y(b.top() + 233. + 1.4 * w), note, TEXT);
        readout(ui, b, "read cards", || {
            format!(
                "{title}. Board {}. Your cards {}. Best five cards {}. {note}",
                card_names(&self.board),
                card_names(&self.pair),
                card_names(&self.hand.best_five)
            )
        });
        let r = second.shrink(21.);
        let top = |y| r.min + vec2(0., y);
        if self.groups.is_empty() {
            let (name, detail) = if self.board.len() == 5 {
                (
                    "All five cards are out",
                    "There are no more community cards. At showdown compare the highest five-card hand each player can make. If those five ranks tie in the same hand category, split the pot.",
                )
            } else {
                (
                    "No higher category next",
                    "No next card moves this hand into a higher category. Cards within the same category can still change which player wins.",
                )
            };
            heading(ui, top(13.), name, 19., TEXT);
            paragraph(ui, r.with_min_y(r.top() + 58.), detail, TEXT);
            readout(ui, r, "no new card", || format!("{name}. {detail}"));
            return false;
        }
        let len = self.groups.len();
        heading(ui, top(13.), "On the next card", 19., TEXT);
        let mut i = self.selected;
        if len > 1 {
            let prev = rect(r.right() - 194., r.top() - 4., 95., 34.);
            let next = rect(r.right() - 92., r.top() - 4., 92., 34.);
            if button(ui, prev, "Previous", None) || key(ui, Key::ArrowLeft) {
                i = (i + len - 1) % len;
            }
            if button(ui, next, "Next rank", None) || key(ui, Key::ArrowRight) {
                i = (i + 1) % len;
            }
        }
        if i != self.selected {
            self.selected = i;
            self.offset = 0;
            ui.ctx().request_discard("Review another hand category");
        }
        let (cat, cards) = &self.groups[i];
        let label_text = format!(
            "{}   ·   {} card{}",
            rank(*cat),
            cards.len(),
            if cards.len() == 1 { "" } else { "s" }
        );
        heading(ui, top(68.), &label_text, 18., MINT);
        let position = format!("Group {} of {len}", i + 1);
        right(ui, r.right_top() + vec2(0., 68.), &position, 14., MUTED);
        let w = ((r.width() - 34.) / 5.)
            .min((r.height() - 258.) / 2.8)
            .min(85.);
        let visible = &cards[self.offset..(self.offset + 10).min(cards.len())];
        for (j, &c) in visible.iter().enumerate() {
            card(
                ui,
                rect(
                    r.left() + (j % 5) as f32 * (w + 8.),
                    r.top() + 99. + (j / 5) as f32 * (w * 1.4 + 9.),
                    w,
                    w * 1.4,
                ),
                c,
            );
        }
        if cards.len() > 10 {
            let bar = rect(r.left(), r.top() + 2.8 * w + 122., r.width(), 35.);
            if self.offset > 0
                && button(ui, bar.with_max_x(bar.left() + 139.), "Earlier cards", None)
            {
                self.offset -= 10;
                ui.ctx().request_discard("Earlier cards");
            }
            if self.offset + 10 < cards.len()
                && button(ui, bar.with_min_x(bar.right() - 139.), "More cards", None)
            {
                self.offset += 10;
                ui.ctx().request_discard("More cards");
            }
        }
        let note = "Only changes to a higher category appear here. Hidden hands may block these cards. An improvement can still lose.";
        paragraph(ui, r.with_min_y(r.bottom() - 74.), note, MUTED);
        readout(ui, r, "higher categories", || {
            format!(
                "On the next card. {label_text}. {position}. Showing {}. {note}",
                card_names(visible)
            )
        });
        false
    }
}
