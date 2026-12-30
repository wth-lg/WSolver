//! Keep the full source so clearing filters and duplicate ownership survive a restart.
use super::super::{OhhReader, Record, Source, Table, annotations::*, filter};
use super::recovery::Recovery;
use crate::{
    desktop::store,
    history::batch::draft::{Draft, Restored},
};
use serde::{Deserialize, Deserializer, Serialize};

pub(super) const NAME_LIMIT: usize = 24;
pub(super) const INVALID: &str = "Damaged or incompatible copy. Your open list is unchanged.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub name: String,
    pub count: usize,
    pub(super) source: String,
    // The key selects the reader before it decides which export owns each ID.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_origins"
    )]
    ohh_v1: Option<Origins>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_origins"
    )]
    ohh_v2: Option<Origins>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_origins"
    )]
    ohh_v3: Option<Origins>,
    tags: Vec<(String, String)>,
    marks: Vec<Row>,
    // Earlier copies contain only the source, tags and notes.
    view: Option<filter::View>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_queue"
    )]
    queue_v1: Option<Draft>,
}

fn read_queue<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Draft>, D::Error> {
    Draft::deserialize(d).map(Some)
}

pub(super) struct Summary {
    pub name: String,
    pub detail: String,
    pub queued: usize,
    pub jobs: usize,
}

type Origins = Vec<Option<[String; 3]>>;

// English copies omit all reader fields. A present field must contain an array.
fn read_origins<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Origins>, D::Error> {
    Origins::deserialize(d).map(Some)
}

// A single OHH hand without its reader key can look like one rejected English
// row with a valid default bookmark. Never save or restore it as that row.
fn unmarked_ohh(text: &str, records: &[Record]) -> bool {
    matches!(records, [row] if row.id.is_none())
        && text
            .trim_start_matches('\u{feff}')
            .trim_start()
            .starts_with('{')
        && OhhReader::V3
            .records(text)
            .iter()
            .any(|r| r.review.is_some())
}

fn origins(records: &[Record]) -> Origins {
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
    pub fn capture(name: &str, table: &Table, include_queue: bool) -> Result<Self, &'static str> {
        if !valid(name, NAME_LIMIT) {
            return Err("Choose a name of 1 to 24 characters.");
        }
        if table.text.trim().is_empty() {
            return Err("Load a hand history before saving a copy.");
        }
        if table.source == Source::Imported && unmarked_ohh(&table.text, &table.hands) {
            return Err("Import this hand as Open Hand History before saving.");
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
        let reader = (table.source == Source::Ohh).then_some(table.ohh_reader);
        Ok(Self {
            name: name.into(),
            count: table.hands.len(),
            source: table.text.clone(),
            ohh_v1: (reader == Some(OhhReader::V1)).then(|| origins(&table.hands)),
            ohh_v2: (reader == Some(OhhReader::V2)).then(|| origins(&table.hands)),
            ohh_v3: (reader == Some(OhhReader::V3)).then(|| origins(&table.hands)),
            tags,
            marks,
            view: Some(filter::View::capture(table)),
            queue_v1: include_queue
                .then(|| table.queue.draft(&table.hands))
                .transpose()?,
        })
    }

    fn ohh(&self) -> Result<Option<(OhhReader, &Origins)>, &'static str> {
        match (&self.ohh_v1, &self.ohh_v2, &self.ohh_v3) {
            (None, None, None) => Ok(None),
            (Some(ids), None, None) => Ok(Some((OhhReader::V1, ids))),
            (None, Some(ids), None) => Ok(Some((OhhReader::V2, ids))),
            (None, None, Some(ids)) => Ok(Some((OhhReader::V3, ids))),
            _ => Err(INVALID),
        }
    }

    pub fn decode(json: &[u8]) -> Option<Self> {
        let s: Self = serde_json::from_slice(json).ok()?;
        (valid(&s.name, NAME_LIMIT)
            && !s.source.trim().is_empty()
            && s.source.len() <= wsolver::MAX_INPUT_BYTES
            && s.ohh().ok()?.is_none_or(|(_, ids)| ids.len() == s.count)
            && s.tags.len() <= TAG_LIMIT
            && s.marks.len() <= s.count
            && s.view.as_ref().is_none_or(|v| v.valid(s.count))
            && s.queue_v1
                .as_ref()
                .is_none_or(|q| s.view.is_some() && q.validate().is_ok())
            && (1..=s.source.len()).contains(&s.count))
        .then_some(s)
    }

    pub fn preview(self) -> Summary {
        let detail = self.view.map_or_else(
            || super::record_count(self.count),
            |v| v.summary(self.count),
        );
        let detail = if self.ohh_v1.is_some() {
            format!("OHH · 2 seats only · {detail}")
        } else if self.ohh_v2.is_some() {
            format!("OHH · older rules · {detail}")
        } else if self.ohh_v3.is_some() {
            format!("OHH · {detail}")
        } else {
            detail
        };
        Summary {
            name: self.name,
            detail,
            queued: self.queue_v1.as_ref().map_or(0, Draft::count),
            jobs: self.queue_v1.as_ref().map_or(1, Draft::jobs),
        }
    }

    fn replay(&self) -> Result<(Source, OhhReader, Vec<Record>), &'static str> {
        if let Some((reader, expected)) = self.ohh()? {
            let records = reader.records(&self.source);
            if !records.iter().any(|r| r.review.is_some()) || *expected != origins(&records) {
                return Err(INVALID);
            }
            Ok((Source::Ohh, reader, records))
        } else {
            let records = Source::Imported.records(&self.source);
            if unmarked_ohh(&self.source, &records) {
                return Err(INVALID);
            }
            Ok((Source::Imported, OhhReader::V3, records))
        }
    }

    fn original_queue(&self, records: &[Record]) -> Result<Option<Restored>, &'static str> {
        let restored = self
            .queue_v1
            .as_ref()
            .map(|q| q.resolve(records))
            .transpose()?;
        if restored.as_ref().is_some_and(|r| r.moved != 0) {
            return Err(INVALID);
        }
        Ok(restored)
    }

    pub fn queue_for(&self, current: &[Record]) -> Result<Restored, &'static str> {
        // A valid current replay must not hide damage to the saved copy.
        let (_, _, records) = self.replay()?;
        self.validate(&records)?;
        self.original_queue(&records)?;
        self.queue_v1.as_ref().ok_or(INVALID)?.resolve(current)
    }

    pub fn restore(self, table: &mut Table) -> Result<Option<Box<Recovery>>, &'static str> {
        let (source, reader, records) = self.replay()?;
        let Ok((filter, selected)) = self.validate(&records) else {
            if source == Source::Ohh || self.queue_v1.is_some() {
                return Err(INVALID);
            }
            return Recovery::prepare(&self, records).map(Some);
        };
        let restored = self.original_queue(&records)?;
        table.install(source, self.source, records, filter);
        table.ohh_reader = reader;
        if let Some(hit) = selected {
            table.select(hit);
        }
        if let Some(restored) = restored {
            table.queue.resume(restored);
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
