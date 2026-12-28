//! Keep the full source so clearing filters and duplicate ownership survive a restart.
use super::super::{Record, Source, Table, annotations::*, filter};
use super::recovery::Recovery;
use crate::desktop::store;
use serde::{Deserialize, Serialize};

pub(super) const NAME_LIMIT: usize = 24;
pub(super) const INVALID: &str = "Damaged or incompatible copy. Your open list is unchanged.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub name: String,
    pub count: usize,
    pub(super) source: String,
    // Existing copies are English. OHH binds every position, including duplicates,
    // before restoring the view and its index-based annotations.
    #[serde(skip_serializing_if = "Option::is_none")]
    ohh_v1: Option<Vec<Option<[String; 3]>>>,
    tags: Vec<(String, String)>,
    marks: Vec<Row>,
    // Earlier copies contain only the source, tags and notes.
    view: Option<filter::View>,
}

fn origins(records: &[Record]) -> Vec<Option<[String; 3]>> {
    records
        .iter()
        .map(|r| {
            let o = &r.ohh.as_ref()?.origin;
            Some([
                o.network_name.clone(),
                o.site_name.clone(),
                o.game_number.clone(),
            ])
        })
        .collect()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    index: usize,
    line: usize,
    id: Option<String>,
    note: String,
    tags: Vec<usize>,
}

fn valid(name: &str, limit: usize) -> bool {
    store::valid_name(name)
        && name.chars().count() <= limit
        && !name.contains(['\u{2028}', '\u{2029}'])
}

impl Snapshot {
    pub fn capture(name: &str, table: &Table) -> Result<Self, &'static str> {
        if !valid(name, NAME_LIMIT) {
            return Err("Choose a name of 1 to 24 characters.");
        }
        if table.text.trim().is_empty() {
            return Err("Load a hand history before saving a copy.");
        }
        let book = &table.filter.marks;
        let mut tags = vec![];
        for tag in &book.tags {
            let (_, color) = COLORS
                .iter()
                .find(|(c, _)| *c == tag.color)
                .ok_or(INVALID)?;
            if !valid(&tag.name, NAME) {
                return Err("Check your tag names for line breaks or control characters.");
            }
            tags.push((tag.name.clone(), color.to_string()));
        }
        let mut marks = vec![];
        for (&index, mark) in &book.rows {
            let record = table.hands.get(index).ok_or(INVALID)?;
            marks.push(Row {
                index,
                line: record.line,
                id: record.id.clone(),
                note: mark.note.clone(),
                tags: mark
                    .tags
                    .iter()
                    .map(|t| book.tags.iter().position(|x| x == t).ok_or(INVALID))
                    .collect::<Result<_, _>>()?,
            });
        }
        Ok(Self {
            name: name.into(),
            count: table.hands.len(),
            source: table.text.clone(),
            ohh_v1: (table.source == Source::Ohh).then(|| origins(&table.hands)),
            tags,
            marks,
            view: Some(filter::View::capture(table)),
        })
    }

    pub fn decode(json: &[u8]) -> Option<Self> {
        let s: Self = serde_json::from_slice(json).ok()?;
        (valid(&s.name, NAME_LIMIT)
            && !s.source.trim().is_empty()
            && s.source.len() <= wsolver::MAX_INPUT_BYTES
            && s.tags.len() <= TAG_LIMIT
            && s.marks.len() <= s.count
            && s.view.as_ref().is_none_or(|v| v.valid(s.count))
            && (1..=s.source.len()).contains(&s.count))
        .then_some(s)
    }

    pub fn preview(self) -> (String, String) {
        let detail = self.view.map_or_else(
            || super::record_count(self.count),
            |v| v.summary(self.count),
        );
        let detail = if self.ohh_v1.is_some() {
            format!("OHH   ·   {detail}")
        } else {
            detail
        };
        (self.name, detail)
    }

    pub fn restore(self, table: &mut Table) -> Result<Option<Box<Recovery>>, &'static str> {
        let source = if self.ohh_v1.is_some() {
            Source::Ohh
        } else {
            Source::Imported
        };
        let records = source.records(&self.source);
        if let Some(expected) = &self.ohh_v1
            && (!records.iter().any(|r| r.review.is_some()) || *expected != origins(&records))
        {
            return Err(INVALID);
        }
        let Ok((filter, selected)) = self.validate(&records) else {
            if source == Source::Ohh {
                return Err(INVALID);
            }
            return Recovery::prepare(&self, records).map(Some);
        };
        table.install(source, self.source, records, filter);
        if let Some(hit) = selected {
            table.select(hit);
        }
        Ok(None)
    }

    pub(super) fn validate(
        &self,
        records: &[Record],
    ) -> Result<(filter::Filter, Option<filter::Hit>), &'static str> {
        if records.len() != self.count {
            return Err(INVALID);
        }
        let mut book = Book::default();
        let mut choices = presets();
        for (name, color) in &self.tags {
            let &(color, _) = COLORS.iter().find(|(_, c)| *c == color).ok_or(INVALID)?;
            let tag = Tag {
                name: name.clone(),
                color,
            };
            let key = tag.name.to_lowercase();
            if !valid(&tag.name, NAME) || book.tags.iter().any(|t| t.name.to_lowercase() == key) {
                return Err(INVALID);
            }
            if let Some(existing) = choices.iter().find(|t| t.name.to_lowercase() == key) {
                if *existing != tag {
                    return Err(INVALID);
                }
            } else {
                choices.push(tag.clone());
            }
            book.tags.push(tag);
        }
        if choices.len() > TAG_LIMIT {
            return Err(INVALID);
        }
        let mut used = [false; TAG_LIMIT];
        for row in &self.marks {
            let record = records.get(row.index).ok_or(INVALID)?;
            if record.review.is_none()
                || row.line != record.line
                || row.id != record.id
                || row.note.trim() != row.note
                || row.note.chars().count() > NOTE
                || (row.tags.is_empty() && row.note.is_empty())
                || row.tags.len() > TAG_LIMIT
            {
                return Err(INVALID);
            }
            let mut tags = vec![];
            for &i in &row.tags {
                let tag = book.tags.get(i).ok_or(INVALID)?;
                if tags.contains(tag) {
                    return Err(INVALID);
                }
                used[i] = true;
                tags.push(tag.clone());
            }
            if book
                .rows
                .insert(
                    row.index,
                    Mark {
                        note: row.note.clone(),
                        tags,
                    },
                )
                .is_some()
            {
                return Err(INVALID);
            }
        }
        if used[..book.tags.len()].contains(&false) {
            return Err(INVALID);
        }
        if let Some(view) = &self.view {
            view.restore(records, book).ok_or(INVALID)
        } else {
            let mut filter = filter::Filter::load(records);
            filter.marks = book;
            Ok((filter, None))
        }
    }
}
