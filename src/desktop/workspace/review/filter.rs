//! Combine the player's marks with public actions and their own dealt cards.
mod board;
mod controls;
mod dates;
mod saved;

use board::Board;
pub(super) use saved::View;
use serde::{Deserialize, Serialize};

pub(super) use dates::Span;

use super::*;
use chop_solver::cards::{card_name, rank, rank_char, suit};
use history::{Action, Kind};
use std::collections::HashMap;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum Records {
    #[default]
    All,
    Errors,
    Duplicates,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Step {
    Check,
    Bet,
    Fold,
    Call,
    Raise,
    AllIn,
}

impl Step {
    fn matches(self, a: &Action) -> bool {
        match self {
            Self::Check => matches!(a.kind, Kind::Check),
            Self::Bet => matches!(a.kind, Kind::Bet),
            Self::Fold => matches!(a.kind, Kind::Fold),
            Self::Call => matches!(a.kind, Kind::Call),
            Self::Raise => matches!(a.kind, Kind::Raise { .. }),
            Self::AllIn => {
                a.all_in && matches!(a.kind, Kind::Bet | Kind::Raise { .. } | Kind::Call)
            }
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
enum Scope {
    #[default]
    Any,
    Marked,
    Note,
    Tagged,
    Tag(String),
}

impl Scope {
    fn matches(&self, mark: Option<&annotations::Mark>, query: &str) -> bool {
        let Some(mark) = mark else {
            return *self == Self::Any && query.is_empty();
        };
        if !query.is_empty() && !mark.note.to_lowercase().contains(query) {
            return false;
        }
        match self {
            Self::Any | Self::Marked => true,
            Self::Note => !mark.note.is_empty(),
            Self::Tagged => !mark.tags.is_empty(),
            Self::Tag(name) => mark.tags.iter().any(|t| t.name == *name),
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Criteria {
    records: Records,
    scope: Scope,
    note: String,
    street: Option<Street>,
    #[serde(default, skip_serializing_if = "Board::empty")]
    board: Board,
    line: Vec<Step>,
    hero: bool,
}

impl Criteria {
    fn matches_frame(&self, frame: &history::Frame) -> bool {
        self.street.is_none_or(|s| s == frame.street) && self.board.matches(&frame.board)
    }

    fn matches_line(&self, frame: &history::Frame, action: usize) -> bool {
        let end = action + 1;
        end >= self.line.len()
            && self
                .line
                .iter()
                .zip(&frame.actions[end - self.line.len()..end])
                .all(|(step, a)| step.matches(a))
    }

    // Return the first contiguous match, keeping the original action index
    // (including any earlier blind posts). Never span a street boundary.
    fn target(&self, hand: &Hand) -> Option<Cursor> {
        for (street, frame) in hand.streets.iter().enumerate() {
            if !self.matches_frame(frame) {
                continue;
            }
            if self.line.is_empty() {
                return Some(Cursor { street, action: 0 });
            }
            if let Some(action) = frame.actions.iter().enumerate().position(|(i, a)| {
                (!self.hero || Some(a.seat) == hand.hero) && self.matches_line(frame, i)
            }) {
                return Some(Cursor { street, action });
            }
        }
        None
    }
}

#[derive(Default)]
struct Key {
    duplicate: bool,
    repeated: bool,
    table: String,
    holding: String,
}

impl Key {
    fn new(record: &Record, duplicate: bool) -> Self {
        let mut key = Self {
            duplicate,
            ..Default::default()
        };
        if let Outcome::Replayed { hand } = &record.outcome {
            key.table = hand.table.to_lowercase();
            if let Some(mut cards) = hero_cards(hand) {
                cards.sort_unstable();
                let [b, a] = cards.map(card_name);
                let [low, high] = cards.map(|c| rank_char(rank(c)));
                let ranks = format!("{high}{low}");
                let suffix = if high == low {
                    ""
                } else if suit(cards[0]) == suit(cards[1]) {
                    "s"
                } else {
                    "o"
                };
                key.holding =
                    format!("{a} {b} {a}{b} {b}{a} {ranks} {ranks}{suffix}").to_ascii_lowercase();
            }
        }
        key
    }
}

#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub index: usize,
    pub cursor: Cursor,
}

#[derive(Default)]
pub(super) struct Filter {
    keys: Vec<Key>,
    pub marks: annotations::Book,
    pub hits: Vec<Hit>,
    pub revision: usize,
    query: String,
    labels: Vec<String>,
    criteria: Criteria,
    pub dates: Option<Span>,
    calendar: Option<dates::Editor>,
    pub undated: usize,
    pub outside: usize,
    pub rejected: usize,
    draft: Option<Criteria>,
    preview: Option<(Criteria, usize)>,
    editing_board: Option<String>,
    reset_editor: bool,
    pub reset_scroll: bool,
}

// English duplicate search also includes rejected rows with a readable header.
fn identity(r: &Record) -> Option<history::Identity<'_>> {
    r.identity()
        .or_else(|| r.id.as_deref().map(history::text_identity))
}

#[derive(Default)]
struct Counts {
    matched: usize,
    undated: usize,
    outside: usize,
    rejected: usize,
}

impl Filter {
    pub fn load(records: &[Record]) -> Self {
        let mut filter = Self {
            reset_editor: true,
            ..Default::default()
        };
        filter.reindex(records);
        filter
    }

    pub fn reindex(&mut self, records: &[Record]) {
        let mut counts = HashMap::new();
        for (i, record) in records.iter().enumerate() {
            if let Some(id) = identity(record) {
                let (count, first) = counts.entry(id).or_insert((0, None));
                *count += 1;
                if record.review.is_some() {
                    first.get_or_insert(i);
                }
            }
        }
        self.keys = records
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (count, first) = identity(r).map(|id| counts[&id]).unwrap_or_default();
                let mut key = Key::new(r, count > 1);
                key.repeated = first.is_some_and(|n| i > n) && r.review.is_some();
                key
            })
            .collect();
        self.refresh(records);
    }

    pub fn clear(&mut self, records: &[Record]) {
        self.dismiss();
        self.dates = None;
        self.query.clear();
        self.labels.clear();
        self.reset_editor = true;
        self.criteria = Criteria::default();
        self.refresh(records);
    }

    pub fn duplicate(&self, index: usize) -> bool {
        self.keys[index].duplicate
    }

    // Duplicate search includes all copies. Session grading accepts the first replayable one.
    pub fn repeated(&self, index: usize) -> bool {
        self.keys[index].repeated
    }

    pub fn summary(&self, total: usize) -> String {
        if !self.active() {
            return "No filters applied. Use the Review hand list to narrow these choices.".into();
        }
        let mut parts = vec![format!(
            "Current filter   ·   {} of {total} records",
            self.hits.len()
        )];
        if let Some(span) = self.dates {
            parts.push(span.label());
        }
        if !self.query.trim().is_empty() {
            parts.push(self.query.trim().into());
        }
        parts.extend_from_slice(&self.labels);
        parts.join("   ·   ")
    }

    pub fn street(&self) -> Option<Street> {
        self.criteria.street
    }

    pub fn matches_choice(&self, frame: &history::Frame, action: usize) -> bool {
        self.criteria.matches_frame(frame) && self.criteria.matches_line(frame, action)
    }

    pub fn targets_action(&self) -> bool {
        !self.criteria.line.is_empty() || !self.criteria.board.empty()
    }

    pub fn active(&self) -> bool {
        self.dates.is_some()
            || !self.query.trim().is_empty()
            || self.criteria != Criteria::default()
    }

    pub fn keep_selection(&mut self, records: &[Record], index: usize) -> bool {
        if self.criteria.scope == Scope::Any && self.criteria.note.is_empty() {
            return true;
        }
        self.refresh(records);
        self.hits.binary_search_by_key(&index, |h| h.index).is_ok()
    }

    fn refresh(&mut self, records: &[Record]) {
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        let counts = self.scan(records, &self.criteria, |hit| hits.push(hit));
        self.hits = hits;
        self.undated = counts.undated;
        self.outside = counts.outside;
        self.rejected = counts.rejected;
        self.revision += 1;
        self.reset_scroll = true;
    }

    fn scan(&self, records: &[Record], criteria: &Criteria, mut accept: impl FnMut(Hit)) -> Counts {
        let mut counts = Counts::default();
        let note = criteria.note.trim().to_lowercase();
        let query = self.query.trim().to_lowercase();
        let id_query = query
            .strip_prefix('#')
            .unwrap_or(&query)
            .to_ascii_uppercase();
        let cards = query.split_whitespace().collect::<String>();
        for (index, (record, key)) in records.iter().zip(&self.keys).enumerate() {
            match &record.played {
                None => {
                    counts.undated += 1;
                    if self.dates.is_some() {
                        continue;
                    }
                }
                Some(stamp) if self.dates.is_some_and(|s| !s.contains(stamp.day)) => {
                    counts.outside += 1;
                    continue;
                }
                _ => {}
            }
            if !query.is_empty()
                && !record
                    .id
                    .as_ref()
                    .is_some_and(|id| !id_query.is_empty() && id.contains(&id_query))
                && !record.ohh.as_ref().is_some_and(|source| {
                    let o = &source.origin;
                    let term = query.strip_prefix('#').unwrap_or(&query);
                    !term.is_empty()
                        && [&o.game_number, &o.site_name, &o.network_name]
                            .iter()
                            .any(|field| field.to_lowercase().contains(term))
                })
                && !key.table.contains(&query)
                && !key.holding.split_ascii_whitespace().any(|s| s == cards)
            {
                continue;
            }
            if !criteria.scope.matches(self.marks.rows.get(&index), &note) {
                continue;
            }
            if criteria.records == Records::Duplicates && !key.duplicate {
                continue;
            }
            let cursor = match &record.outcome {
                Outcome::Replayed { hand } if criteria.records != Records::Errors => {
                    let Some(target) = criteria.target(hand) else {
                        continue;
                    };
                    target
                }
                Outcome::Error { .. }
                    if criteria.street.is_none()
                        && criteria.board.empty()
                        && criteria.line.is_empty() =>
                {
                    Cursor::default()
                }
                _ => continue,
            };
            counts.rejected += usize::from(record.review.is_none());
            counts.matched += 1;
            accept(Hit { index, cursor });
        }
        counts
    }
}
