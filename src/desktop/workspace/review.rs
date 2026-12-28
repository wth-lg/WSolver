//! A confirmed handoff sends the public setup and a one-time card selection to Study.
mod annotations;
mod archive;
mod fees;
mod filter;
mod grading;
mod import;
mod models;
mod preflop;
mod rehearsal;
mod replay;
mod results;
mod session;
mod study;

use crate::{
    desktop::{
        Focus,
        model::{Setup, chips},
        paint::*,
    },
    history::{
        self, Hand, Outcome, Record, Street,
        analysis::Request,
        review::{Decision, Review},
    },
};
use chop_solver::cards::parse_card;
use eframe::egui::*;
use preflop::arrival;
use replay::Cursor;
use std::sync::Arc;

const EXAMPLES: &str = include_str!("../../../examples/replay.txt");
const ALL_INS: &str = include_str!("../../../examples/all-in.txt");

#[derive(PartialEq, Clone, Copy)]
enum Source {
    Examples,
    AllIns,
    Imported,
    Ohh,
}

impl Source {
    fn imported(self) -> bool {
        matches!(self, Self::Imported | Self::Ohh)
    }

    fn records(self, text: &str) -> Vec<Record> {
        match self {
            Self::Ohh => OhhReader::V3.records(text),
            _ => history::replay(text),
        }
    }
}

// Reader choice determines which row owns a repeated game ID.
#[derive(Clone, Copy, PartialEq)]
enum OhhReader {
    V1,
    V2,
    V3,
}

impl OhhReader {
    fn records(self, text: &str) -> Vec<Record> {
        match self {
            Self::V1 => history::ohh::records(text),
            Self::V2 => history::ohh::table_records(text),
            Self::V3 => history::ohh::heads_up_finish_records(text),
        }
    }
}

pub(super) enum Transfer {
    Solve(Setup, Focus),
    Draft(Setup),
}

pub struct Table {
    source: Source,
    ohh_reader: OhhReader,
    text: String,
    hands: Arc<[Record]>,
    queue: session::Queue,
    results: Option<results::Results>,
    selected: usize,
    filter: filter::Filter,
    cursor: Cursor,
    grade: grading::Grader,
    preflop: Option<preflop::Panel>,
    arrival: Option<Box<arrival::Panel>>,
    fees: Option<fees::Panel>,
    draft: Option<import::Draft>,
    editor: Option<annotations::Editor>,
    copies: Option<archive::Copies>,
    pending: Option<Box<import::Pending>>,
    reveal: bool,
}

impl Table {
    pub fn new() -> Self {
        let mut table = Self {
            source: Source::Examples,
            ohh_reader: OhhReader::V3,
            text: String::new(),
            hands: Arc::default(),
            queue: session::Queue::default(),
            results: None,
            selected: 0,
            filter: filter::Filter::default(),
            cursor: Cursor::default(),
            grade: grading::Grader::default(),
            preflop: None,
            arrival: None,
            fees: None,
            draft: None,
            editor: None,
            copies: None,
            pending: None,
            reveal: false,
        };
        table.load(Source::Examples, vec![EXAMPLES.to_owned()], false);
        table
    }

    fn install(
        &mut self,
        source: Source,
        text: String,
        records: Vec<Record>,
        filter: filter::Filter,
    ) {
        self.arrival = None;
        self.preflop = None;
        self.fees = None;
        self.source = source;
        self.ohh_reader = OhhReader::V3;
        self.text = text;
        self.queue.reset();
        self.hands = records.into();
        self.filter = filter;
        self.first();
    }

    fn first(&mut self) {
        self.results = None;
        let index = if !self.filter.active() && self.source == Source::Examples {
            example().hand_index
        } else {
            0
        };
        if let Some(&hit) = self.filter.hits.get(index) {
            self.select(hit);
        } else {
            self.grade.reset(false);
            self.reveal = false;
        }
    }

    fn select(&mut self, hit: filter::Hit) {
        self.queue.inspected = None;
        self.selected = hit.index;
        self.cursor = hit.cursor;
        self.reveal = false;
        if self.demo() && !self.filter.active() {
            let review = self.hands[self.selected].review.as_ref().unwrap();
            self.cursor = Cursor::at(&review.decisions[example().decision_index]);
        }
        self.grade
            .reset(self.demo() && self.cursor.street == Street::River as usize);
    }

    fn demo(&self) -> bool {
        self.source == Source::Examples && self.selected == example().hand_index
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        bar: Rect,
        study_busy: bool,
    ) -> Option<Transfer> {
        if let Some(panel) = &mut self.arrival {
            let (close, draft) = panel.show(ui.ctx(), study_busy);
            if close || draft.is_some() {
                self.arrival = None;
                ui.ctx().request_discard("Leave flop ranges");
            }
            return draft.map(Transfer::Draft);
        }
        if let Some(panel) = &mut self.fees {
            if panel.show(ui.ctx()) {
                self.fees = None;
                ui.ctx().request_discard("Return to the river decision");
            }
            return None;
        }
        if let Some(panel) = &mut self.preflop {
            let (close, draft) = panel.show(ui.ctx(), study_busy);
            if close {
                self.preflop = None;
                ui.ctx().request_discard("Return to the cash receipt");
            }
            return draft.map(Transfer::Draft);
        }
        if self.grade.rehearsal.show(ui.ctx(), |index| {
            &self.hands[self.selected]
                .review
                .as_ref()
                .expect("review decision")
                .decisions[index]
                .observed
        }) {
            return None;
        }
        if self.confirm_replace(ui.ctx()) {
            return None;
        }
        // Keep the underlying grade and import controls inactive during a retry or comparison.
        if self.grade.overlay(ui.ctx(), &self.hands, self.selected) {
            return None;
        }
        if ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && let Some(Some(id)) =
                ui.data_mut(|d| d.remove_temp::<Option<Id>>(Id::unique("review return")))
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let imported = self.import(ui, bar);
        self.session(ui, bar);
        if self.draft.is_some() {
            self.filter.dismiss();
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.207).clamp(211., 270.));
        let right = body.with_min_x(body.right() - (body.width() * 0.328).clamp(330., 410.));
        let center = body
            .with_min_x(left.right() + gap)
            .with_max_x(right.left() - gap);
        panel(ui, left);
        let source = self.list(ui, left.shrink(14.));
        self.saved_copies(ui.ctx());
        self.edit_notes(ui.ctx());
        self.show_results(ui.ctx());
        // The grader returns a Study offer for every graded decision, even
        // when its particular setup can't be opened in Study.
        let offer = self.decision(ui, body, center, right);
        let graded = offer.is_some();
        let transfer = offer.and_then(|o| o.show(ui, right.shrink(16.), study_busy));
        if let Some((source, files)) =
            imported.or_else(|| source.map(|(kind, text)| (kind, vec![text])))
        {
            self.load(source, files, graded);
            ui.ctx().request_discard("Review hand list changed");
        }
        transfer.map(|(setup, focus)| Transfer::Solve(setup, focus))
    }

    fn decision(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        center: Rect,
        right: Rect,
    ) -> Option<&mut study::Offer> {
        if self.filter.hits.is_empty() {
            let r = body.with_min_x(center.left());
            panel(ui, r);
            let p = r.min + vec2(28., 42.);
            heading(ui, p, "No matching hands", 21., TEXT);
            paragraph(
                ui,
                r.shrink(28.).with_min_y(p.y + 26.),
                "Try another search, change Filter or clear all filters.",
                MUTED,
            );
            if button(
                ui,
                rect(p.x, p.y + 76., 135., 36.),
                "Clear filters",
                Some(MINT),
            ) {
                self.filter.clear(&self.hands);
                self.first();
                ui.ctx().request_repaint();
            }
            return None;
        }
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
                let duplicate = record.ohh.as_ref().and_then(|s| s.duplicate);
                let title = match duplicate {
                    Some(history::ohh::Duplicate::Repeat) => {
                        format!("Repeated export at line {line_number}")
                    }
                    Some(history::ohh::Duplicate::Conflict) => {
                        format!("Conflicting export at line {line_number}")
                    }
                    None => format!("Could not replay line {line_number}"),
                };
                heading(ui, p, title, 21., CORAL);
                let detail = match duplicate {
                    Some(history::ohh::Duplicate::Repeat) => {
                        "This export matches the first valid copy."
                    }
                    Some(history::ohh::Duplicate::Conflict) => {
                        "This export differs from the first valid copy with this network, site and game ID."
                    }
                    None if self.ohh_reader == OhhReader::V1 => {
                        "The two-seat reader skipped this hand. This copy keeps your notes on the original hands."
                    }
                    None => message,
                };
                paragraph(ui, r.shrink(24.).with_min_y(p.y + 30.), detail, TEXT);
                paragraph(
                    ui,
                    r.shrink(24.).with_min_y(p.y + 70.),
                    if duplicate.is_some() {
                        "Only the first copy can be replayed or graded. Search its game ID to find it."
                    } else if self.ohh_reader != OhhReader::V3 {
                        "This copy keeps its original rules and notes. To try the current rules, import the original .ohh file as a separate list."
                    } else if self.source == Source::Ohh {
                        import::OHH_RULES
                    } else {
                        "Include the full English USD cash hand from PokerStars, PokerCraft or ACR, through the summary. Other hands in this batch remain available."
                    },
                    MUTED,
                );
                return None;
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
        let moved = next != self.cursor;
        if !moved
            && hand.players.len() > 2
            && self.cursor.street <= Street::Flop as usize
            && !self.grade.busy()
            && !self.queue.busy()
            && button(
                ui,
                rect(center.left() + 82., center.top() + 102., 164., 27.),
                "Study flop ranges",
                None,
            )
            && !repeating(ui)
            && ui.input(|i| i.raw.dropped_files.is_empty())
        {
            remember_focus(ui);
            self.arrival = Some(Box::new(arrival::Panel::open(ui.ctx(), self)));
            ui.ctx().request_discard("Check the flop start");
            return None;
        }
        if !moved
            && self.cursor.street == Street::River as usize
            && !review.omissions.iter().any(|o| {
                o.street == Street::River && o.reason == history::review::Reason::EffectiveAllIn
            })
        {
            let entry = rect(center.left() + 82., center.top() + 102., 164., 27.);
            self.fees = fees::entry(ui, entry, hand, self.cursor.action);
            if self.fees.is_some() {
                ui.ctx().request_discard("Compare the river call");
                return None;
            }
        }
        if moved {
            self.queue.inspected = None;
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
        if self.cursor.street == Street::Preflop as usize {
            self.preflop = preflop::receipt(
                ui,
                right.shrink(16.),
                hand,
                self.cursor.action,
                self.filter.duplicate(self.selected),
                self.grade.busy() || self.queue.busy() || moved,
            );
            if self.preflop.is_some() {
                remember_focus(ui);
            }
            return None;
        }
        self.grade.show(
            ui,
            right.shrink(16.),
            hand,
            review,
            filter::Hit {
                index: self.selected,
                cursor: self.cursor,
            },
            &mut self.queue,
        )
    }

    fn list(&mut self, ui: &mut Ui, r: Rect) -> Option<(Source, String)> {
        let imported = self.source.imported();
        let (top, changed) = self.filter.header(ui, r, &self.hands, imported);
        if changed {
            self.first();
        }
        let mut results = rect(r.left(), r.bottom() - 188., r.width(), 36.);
        if !self.filter.hits.is_empty() && self.hands[self.selected].review.is_some() {
            let split = r.right() - 70.;
            self.notes_button(ui, results.with_max_x(split - 6.));
            results.set_left(split);
        }
        if button(ui, results, "Results", None) {
            self.results = Some(results::Results::new(&self.hands, &self.filter.hits));
        }
        let list = r.with_min_y(top).with_max_y(results.top() - 10.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("review list", imported))
                .max_rect(list),
        );
        child.shrink_clip_rect(list);
        let mut choose = None;
        const HEIGHT: f32 = 82.;
        let mut scroll = ScrollArea::vertical();
        if std::mem::take(&mut self.filter.reset_scroll) {
            let row = self
                .filter
                .hits
                .partition_point(|h| h.index < self.selected);
            scroll =
                scroll.vertical_scroll_offset(row as f32 * (HEIGHT + ui.spacing().item_spacing.y));
        }
        scroll.show_rows(&mut child, HEIGHT, self.filter.hits.len(), |ui, rows| {
            for row_index in rows {
                let result = self.filter.hits[row_index];
                let i = result.index;
                let item = &self.hands[i];
                let (_, row) = ui.allocate_space(vec2(list.width() - 6., HEIGHT));
                let b = hit(ui, row, ("hand", i));
                if b.clicked() {
                    choose = Some(result);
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
                let hint = match (&item.ohh, item.id.as_deref()) {
                    (Some(source), _) => {
                        let o = &source.origin;
                        format!(
                            "Hand {} · Line {}\nNetwork  {}\nSite  {}\nGame  {}",
                            i + 1,
                            item.line,
                            o.network_name,
                            o.site_name,
                            o.game_number
                        )
                    }
                    (_, Some(id)) if (13..=64).contains(&id.len()) => {
                        format!("Hand {} · Line {} · #{id}", i + 1, item.line)
                    }
                    _ => format!("Hand {} · Line {}", i + 1, item.line),
                };
                let mark = self.filter.marks.rows.get(&i);
                let hint = if mark.is_some() {
                    format!("{hint} · Marked")
                } else {
                    hint
                };
                let day = item.played.as_ref().map_or_else(
                    || "Undated".to_owned(),
                    |p| format!("{}  ·  {}", p.day, p.zone.as_deref().unwrap_or("no zone")),
                );
                let hint = format!("{hint} · {day}");
                selection(ui, &b, selected, || hint.clone());
                b.on_hover_text(hint);
                let inner = row.shrink(10.);
                let id = hand_id(item);
                let mut title = inner;
                if let Some(mark) = mark {
                    mark.bookmark(ui, inner.min + vec2(0., 4.));
                    title.min.x += 17.;
                }
                fit(
                    ui,
                    title
                        .with_max_x(inner.right() - 57.)
                        .with_max_y(inner.top() + 23.),
                    &id,
                    if id.len() > 11 { 13. } else { 15. },
                    if selected { MINT } else { TEXT },
                );
                let duplicate = self.filter.duplicate(i);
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
                        if let Some(source) = &item.ohh {
                            let site = &source.origin.site_name;
                            if duplicate {
                                (format!("First copy  ·  {site}"), MINT)
                            } else {
                                (
                                    format!("{site}  ·  ${:.2} BB", hand.big_blind as f64 / 100.),
                                    MUTED,
                                )
                            }
                        } else if duplicate {
                            (format!("Line {}  ·  Duplicate", item.line), GOLD)
                        } else {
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
                    }
                    Outcome::Error { line_number, .. } if duplicate => {
                        let (name, color) = match item.ohh.as_ref().and_then(|s| s.duplicate) {
                            Some(history::ohh::Duplicate::Repeat) => ("Repeat", GOLD),
                            Some(history::ohh::Duplicate::Conflict) => ("Conflict", GOLD),
                            None => ("Dup ID · Error", CORAL),
                        };
                        (format!("Line {line_number} · {name}"), color)
                    }
                    Outcome::Error { line_number, .. } => {
                        (format!("Line {line_number}  ·  Rejected"), CORAL)
                    }
                };
                fit(
                    ui,
                    inner
                        .with_min_y(inner.top() + 23.)
                        .with_max_y(inner.top() + 43.),
                    &day,
                    13.,
                    TEXT,
                );
                fit(ui, inner.with_min_y(inner.bottom() - 18.), &note, 13., col);
            }
        });
        if let Some(i) = choose {
            self.select(i);
        }
        let x = r.left();
        let y = r.bottom() - 136.;
        let w = (r.width() - 6.) / 2.;
        if button(
            ui,
            rect(x, y - 5., if imported { w } else { r.width() }, 32.),
            "Saved copies",
            None,
        ) {
            self.copies = Some(archive::Copies::new());
        }
        let mut next = None;
        if imported && button(ui, rect(x + w + 6., y - 5., w, 32.), "Clear import", None) {
            next = Some((Source::Examples, EXAMPLES.to_owned()));
        }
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
                next = Some((source, text.to_owned()));
            }
        }
        let origin = self
            .hands
            .get(self.selected)
            .and_then(|r| r.ohh.as_deref())
            .filter(|_| !self.filter.hits.is_empty())
            .map(|s| &s.origin);
        if self.filter.dates.is_some() {
            let f = &self.filter;
            fit(
                ui,
                rect(x, y + 77., r.width(), 19.),
                &format!("{} undated  ·  {} outside", f.undated, f.outside),
                13.,
                MUTED,
            );
            fit(
                ui,
                rect(x, y + 96., r.width(), 19.),
                &format!("{} rejected in this view", f.rejected),
                13.,
                MUTED,
            );
            fit(
                ui,
                rect(x, y + 115., r.width(), 19.),
                origin.map_or("Keep via Saved copies", |o| o.network_name.as_str()),
                13.,
                TEXT,
            );
        } else if self.source == Source::Ohh {
            if let Some(o) = origin {
                let row = &self.hands[self.selected];
                let kind = match &row.outcome {
                    _ if self.ohh_reader == OhhReader::V1 => "OHH · 2 seats only".into(),
                    _ if self.ohh_reader == OhhReader::V2 => "OHH · older rules".into(),
                    Outcome::Replayed { hand } => format!("OHH · {} dealt", hand.players.len()),
                    Outcome::Error { .. } => "OHH".into(),
                };
                fit(
                    ui,
                    rect(x, y + 83., r.width(), 20.),
                    &format!("{kind} · Line {}", row.line),
                    14.,
                    TEXT,
                );
                fit(
                    ui,
                    rect(x, y + 106., r.width(), 20.),
                    &format!("Network  ·  {}", o.network_name),
                    13.,
                    MUTED,
                );
            } else {
                label(ui, pos2(x, y + 99.), "Open Hand History", 14., MUTED);
            }
        } else if !self.filter.hits.is_empty()
            && let Some(row) = self.hands.get(self.selected)
            && let Some(number) = row.id.as_deref().and_then(|id| id.strip_prefix("ACR"))
        {
            let line = match &row.outcome {
                Outcome::Replayed { hand } => format!("Line {}  ·  {}", row.line, hand.table),
                Outcome::Error { .. } => format!("Line {}", row.line),
            };
            fit(
                ui,
                rect(x, y + 83., r.width(), 20.),
                &format!("ACR #{number}"),
                if number.len() > 16 { 12. } else { 14. },
                TEXT,
            );
            fit(ui, rect(x, y + 106., r.width(), 20.), &line, 13., MUTED);
        } else {
            paragraph(
                ui,
                r.with_min_y(y + 83.),
                "Drop up to 6 English or .ohh files. USD cash, 1 MiB total.",
                MUTED,
            );
        }
        next
    }
}

// A double-click can land on a newly opened choice. Held keys can click focused buttons too.
fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.pointer.button_double_clicked(PointerButton::Primary)
            || i.pointer.button_triple_clicked(PointerButton::Primary)
            || i.events.iter().any(|event| {
                matches!(
                    event,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
    })
}

fn hand_id(record: &Record) -> String {
    if let Some(source) = &record.ohh {
        let id = &source.origin.game_number;
        let len = id.chars().count();
        return if len > 12 {
            format!("#…{}", id.chars().skip(len - 10).collect::<String>())
        } else {
            format!("#{id}")
        };
    }
    match record.id.as_deref() {
        Some(id) if id.starts_with("ACR") && id.len() > 12 => {
            format!("#ACR…{}", &id[id.len() - 7..])
        }
        Some(id) if id.starts_with("HD") || id.starts_with("RC") => {
            if id.len() <= 14 {
                format!("#{id}")
            } else {
                format!("#{}…{}", &id[..2], &id[id.len() - 8..])
            }
        }
        Some(id) if id.len() > 12 => format!("#…{}", &id[id.len() - 10..]),
        Some(id) => format!("#{id}"),
        None => "Unknown".into(),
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

fn selection(ui: &Ui, row: &Response, selected: bool, name: impl Fn() -> String) {
    let r = row.rect;
    if selected {
        let inset = r.height() * 0.16;
        ui.painter().rect_filled(
            rect(r.left() + 3., r.top() + inset, 3., r.height() - 2. * inset),
            2,
            MINT,
        );
    }
    if row.has_focus() {
        ui.painter()
            .rect_stroke(r, 8, Stroke::new(2., TEXT), StrokeKind::Inside);
    }
    row.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, name()));
    ui.ctx()
        .accesskit_node_builder(row.id, |n| n.set_selected(selected));
}

// The receipt and retry replace the workspace until their modal closes.
fn remember_focus(ui: &Ui) {
    if let Some(id) = ui.memory(|m| m.focused()) {
        ui.data_mut(|d| d.insert_temp(Id::unique("review return"), Some(id)));
    }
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
