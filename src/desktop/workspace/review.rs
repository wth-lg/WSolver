//! Review owns the current import and never writes to the Study setup or shelf.
mod grading;
mod import;
mod replay;

use crate::{
    desktop::{model::chips, paint::*},
    history::{
        self, Hand, Outcome, Record, Street,
        analysis::Request,
        review::{Decision, Review},
    },
};
use chop_solver::cards::parse_card;
use eframe::egui::*;
use replay::Cursor;

const EXAMPLES: &str = include_str!("../../../examples/replay.txt");
const ALL_INS: &str = include_str!("../../../examples/all-in.txt");

#[derive(PartialEq, Clone, Copy)]
enum Source {
    Examples,
    AllIns,
    Imported,
}

pub struct Table {
    source: Source,
    hands: Vec<Record>,
    selected: usize,
    cursor: Cursor,
    grade: grading::Grader,
    draft: Option<import::Draft>,
    reveal: bool,
}

impl Table {
    pub fn new() -> Self {
        let mut table = Self {
            source: Source::Examples,
            hands: Vec::new(),
            selected: 0,
            cursor: Cursor::default(),
            grade: grading::Grader::default(),
            draft: None,
            reveal: false,
        };
        table.load(Source::Examples, EXAMPLES);
        table
    }

    fn load(&mut self, source: Source, text: &str) {
        self.source = source;
        self.hands = history::replay(text);
        self.select(if source == Source::Examples {
            example().hand_index
        } else {
            0
        });
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.cursor = Cursor::default();
        self.reveal = false;
        if self.demo() {
            let review = self.hands[index].review.as_ref().unwrap();
            self.cursor = Cursor::at(&review.decisions[example().decision_index]);
        }
        self.grade.reset(self.demo());
    }

    fn demo(&self) -> bool {
        self.source == Source::Examples && self.selected == example().hand_index
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, bar: Rect) {
        self.import(ui, bar);
        let left = body.with_max_x(body.left() + (body.width() * 0.207).clamp(211., 270.));
        let right = body.with_min_x(body.right() - (body.width() * 0.328).clamp(330., 410.));
        let center = body
            .with_min_x(left.right() + gap)
            .with_max_x(right.left() - gap);
        panel(ui, left);
        self.list(ui, left.shrink(14.));
        let record = &self.hands[self.selected];
        let hand = match &record.outcome {
            Outcome::Replayed { hand } => hand,
            Outcome::Error {
                line_number,
                message,
            } => {
                let r = body.with_min_x(center.left());
                panel(ui, r);
                let p = r.min + vec2(24., 36.);
                heading(
                    ui,
                    p,
                    format!("Could not replay line {line_number}"),
                    21.,
                    CORAL,
                );
                label(ui, p + vec2(0., 36.), message, 16., TEXT);
                paragraph(
                    ui,
                    r.shrink(24.).with_min_y(p.y + 70.),
                    "Import a complete English PokerStars USD no-limit Hold’em cash hand, including the summary. Other hands in this batch remain available.",
                    MUTED,
                );
                return;
            }
        };
        let review = record
            .review
            .as_ref()
            .expect("a replayed hand has a review");
        panel(ui, center);
        let next = replay::show(
            ui,
            center.shrink(16.),
            hand,
            review,
            self.cursor,
            &mut self.reveal,
        );
        if next != self.cursor {
            if next.street != self.cursor.street {
                self.grade
                    .reset(self.demo() && next.street == Street::River as usize);
            } else {
                self.grade.invalidate();
            }
            self.cursor = next;
            ui.ctx().request_repaint();
        }
        panel(ui, right);
        self.grade.show(
            ui,
            right.shrink(16.),
            hand,
            review,
            self.cursor,
            self.demo(),
        );
    }

    fn list(&mut self, ui: &mut Ui, r: Rect) {
        let top = r.min;
        heading(ui, top + vec2(0., 14.), "Hands", 21., TEXT);
        right(
            ui,
            r.right_top() + vec2(0., 14.),
            self.hands.len(),
            15.,
            MUTED,
        );
        let imported = self.source == Source::Imported;
        label(
            ui,
            top + vec2(0., 43.),
            if imported {
                "Imported · in memory"
            } else {
                "Synthetic examples"
            },
            14.,
            MUTED,
        );
        let list = r.with_min_y(r.top() + 64.).with_max_y(r.bottom() - 148.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("review list", imported))
                .max_rect(list),
        );
        child.shrink_clip_rect(list);
        let mut choose = None;
        ScrollArea::vertical().show_rows(&mut child, 71., self.hands.len(), |ui, rows| {
            for i in rows {
                let item = &self.hands[i];
                let (_, row) = ui.allocate_space(vec2(list.width() - 6., 71.));
                let b = hit(ui, row, ("hand", i));
                if b.clicked() {
                    choose = Some(i);
                }
                let selected = self.selected == i;
                ui.painter().rect_filled(
                    row,
                    9,
                    if selected {
                        rgb(25, 60, 62)
                    } else if b.hovered() {
                        rgb(34, 44, 60)
                    } else {
                        WELL
                    },
                );
                if selected {
                    outline(ui, row, 9, MINT);
                }
                b.on_hover_text(format!("Hand {} · Line {}", i + 1, item.line));
                let inner = row.shrink(10.);
                let id = item.id.as_ref().map_or_else(
                    || "Unknown".into(),
                    |id| {
                        if id.len() > 12 {
                            format!("#…{}", &id[id.len() - 10..])
                        } else {
                            format!("#{id}")
                        }
                    },
                );
                fit(
                    ui,
                    inner
                        .with_max_x(inner.right() - 57.)
                        .with_max_y(inner.top() + 23.),
                    &id,
                    if id.len() > 11 { 13. } else { 15. },
                    if selected { MINT } else { TEXT },
                );
                let (note, col) = match &item.outcome {
                    Outcome::Replayed { hand } => {
                        if let Some(cards) = hero_cards(hand) {
                            combo(
                                ui,
                                Rect::from_center_size(
                                    inner.right_top() + vec2(-26., 12.),
                                    vec2(56., 22.),
                                ),
                                cards,
                            );
                        }
                        (
                            format!(
                                "{} seats  ·  ${:.2} / ${:.2}",
                                hand.players.len(),
                                hand.small_blind as f64 / 100.,
                                hand.big_blind as f64 / 100.
                            ),
                            MUTED,
                        )
                    }
                    Outcome::Error { line_number, .. } => {
                        (format!("Line {line_number}  ·  Rejected"), CORAL)
                    }
                };
                fit(ui, inner.with_min_y(inner.bottom() - 21.), &note, 13., col);
            }
        });
        if let Some(i) = choose {
            self.select(i);
        }
        let x = r.left();
        let y = r.bottom() - 136.;
        if imported && button(ui, rect(x, y - 5., r.width(), 32.), "Clear import", None) {
            self.load(Source::Examples, EXAMPLES);
        } else if !imported {
            heading(ui, pos2(x, y + 10.), "Try a sample", 14., TEXT);
        }
        let w = (r.width() - 6.) / 2.;
        for (i, (source, name, text)) in [
            (Source::Examples, "Examples", EXAMPLES),
            (Source::AllIns, "All-ins", ALL_INS),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                rect(x + i as f32 * (w + 6.), y + 35., w, 34.),
                name,
                (self.source == source).then_some(MINT),
            ) {
                self.load(source, text);
            }
        }
        paragraph(
            ui,
            r.with_min_y(y + 83.),
            "Drop a PokerStars text file here or paste hands above. Up to 1 MiB.",
            MUTED,
        );
    }
}

fn example() -> &'static Request {
    static EXAMPLE: std::sync::LazyLock<Request> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("../../../examples/analyze.json")).unwrap()
    });
    &EXAMPLE
}

fn hero_cards(hand: &Hand) -> Option<[u8; 2]> {
    let [a, b] = hand
        .players
        .iter()
        .find(|p| Some(p.seat) == hand.hero)?
        .cards
        .as_ref()?;
    Some([parse_card(a).ok()?, parse_card(b).ok()?])
}

fn fit(ui: &mut Ui, r: Rect, s: &str, size: f32, color: Color32) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.add(
        Label::new(RichText::new(s).size(size).color(color))
            .selectable(false)
            .truncate(),
    );
}
