//! The left column partitions the reached range by poker rank.
//! The right column contains more specific, overlapping properties.
use super::super::result::percent;
use super::*;
use chop_solver::equity::combo_cards;
use wsolver::equity::features::{Category, Detail, describe};
use wsolver::table::external::board::Analysis;

const NAMES: [&str; 16] = [
    "All hands",
    "High card",
    "One pair",
    "Two pair",
    "Three of a kind",
    "Straight",
    "Flush",
    "Full house or better",
    "Overpair",
    "Top pair",
    "Middle pair",
    "Bottom pair",
    "Set",
    "Straight draw",
    "Flush draw",
    "Both draws",
];

#[derive(Default)]
struct Slice {
    hands: Vec<usize>,
    mass: f64,
}

pub(super) struct Bands {
    rows: [Slice; 16],
}

pub(super) enum Choice {
    Back,
    Pick(usize),
}

impl Bands {
    pub(super) fn new(p: &Analysis, cards: &[Card]) -> Self {
        let mut rows: [Slice; 16] = Default::default();
        for (h, v) in p.hands() {
            let f = describe(cards, combo_cards(h)).unwrap();
            let category = match f.category {
                Category::HighCard => 1,
                Category::OnePair => 2,
                Category::TwoPair => 3,
                Category::ThreeOfAKind => 4,
                Category::Straight => 5,
                Category::Flush => 6,
                Category::FullHouse | Category::FourOfAKind | Category::StraightFlush => 7,
            };
            let mut add = |i: usize| {
                rows[i].hands.push(h);
                rows[i].mass += v.probability;
            };
            add(0);
            add(category);
            match f.detail {
                Some(Detail::Overpair) => add(8),
                Some(Detail::TopPair) => add(9),
                Some(Detail::MiddlePair) => add(10),
                Some(Detail::BottomPair) => add(11),
                Some(Detail::Set) => add(12),
                _ => {}
            }
            if f.draws.straight != 0 {
                add(13);
            }
            if f.draws.flush != 0 {
                add(14);
            }
            if f.draws.straight != 0 && f.draws.flush != 0 {
                add(15);
            }
        }
        Self { rows }
    }

    pub(super) fn ids(&self, i: usize) -> &[usize] {
        &self.rows[i].hands
    }

    pub(super) fn summary(&self, i: usize) -> String {
        let row = &self.rows[i];
        format!(
            "{}   ·   {} of the full range. Select a square to see its suits.",
            NAMES[i],
            percent(row.mass)
        )
    }

    pub(super) fn show(&self, ui: &Ui, head: Rect, area: Rect, which: usize) -> Option<Choice> {
        heading(ui, head.left_center(), "Filter hands", 19., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 151.),
            "Back to grid",
            None,
        ) || key(ui, Key::Escape)
            || key(ui, Key::F)
        {
            return Some(Choice::Back);
        }
        let mut selected = None;
        for column in 0..2 {
            let panel_rect = if column == 0 {
                area.with_max_x(area.center().x - 6.)
            } else {
                area.with_min_x(area.center().x + 6.)
            };
            panel(ui, panel_rect);
            let b = panel_rect.shrink(18.);
            let (title, detail) = if column == 0 {
                (
                    "Made hands",
                    "Each hand has one rank. Share is weighted by how often each hand gets here.",
                )
            } else {
                (
                    "Pairs, sets and draws",
                    "Groups can overlap. A draw can improve on the next card. Improving does not guarantee a win.",
                )
            };
            heading(ui, b.min + vec2(0., 11.), title, 17., TEXT);
            right(
                ui,
                pos2(b.right() - 106., b.top() + 12.),
                "Hands",
                14.,
                MUTED,
            );
            right(
                ui,
                pos2(b.right() - 11., b.top() + 12.),
                "Share",
                14.,
                MUTED,
            );
            let h = ((b.height() - 98.) / 8.).min(65.);
            for i in 0..8 {
                let index = column * 8 + i;
                let r = rect(b.left(), b.top() + 38. + h * i as f32, b.width(), h - 4.);
                let row = &self.rows[index];
                let name = NAMES[index];
                let share = percent(row.mass);
                let active = !row.hands.is_empty();
                let hot = if active {
                    let x = hit(ui, r, ("filter hands", index));
                    x.widget_info(|| {
                        WidgetInfo::labeled(Role::Button, true, format!("Filter by {name}"))
                    });
                    if x.clicked() {
                        selected = Some(Choice::Pick(index));
                    }
                    x.has_focus() || x.hovered()
                } else {
                    false
                };
                ui.painter().rect_filled(r, 8, WELL);
                if index == which || hot {
                    outline(ui, r, 8, if index == which { MINT } else { BLUE });
                }
                let color = if active { TEXT } else { MUTED };
                heading(ui, r.left_center() + vec2(13., 0.), name, 15., color);
                right(
                    ui,
                    r.right_center() - vec2(106., 0.),
                    row.hands.len().to_string(),
                    15.,
                    color,
                );
                right(
                    ui,
                    r.right_center() - vec2(11., 0.),
                    &share,
                    15.,
                    if active { MINT } else { MUTED },
                );
                readout(ui, r, ("strength", index), || {
                    format!(
                        "{name}. {} hands. {share} of the full range.",
                        row.hands.len()
                    )
                });
            }
            paragraph(ui, b.with_min_y(b.bottom() - 50.), detail, MUTED);
            readout(
                ui,
                b.with_min_y(b.bottom() - 50.),
                ("category notes", column),
                || detail.into(),
            );
        }
        selected
    }
}
