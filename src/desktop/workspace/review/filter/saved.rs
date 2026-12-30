//! Store the query and bookmark. Rebuild the hits against the complete saved source.
use super::*;
use history::Date;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in super::super) struct View {
    query: String,
    criteria: Criteria,
    dates: Option<[String; 2]>,
    matched: usize,
    selected: Option<Bookmark>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bookmark {
    index: usize,
    line: usize,
    id: Option<String>,
    street: usize,
    action: usize,
}

impl View {
    pub fn capture(table: &Table) -> Self {
        let f = &table.filter;
        Self {
            query: f.query.clone(),
            criteria: f.criteria.clone(),
            dates: f.dates.map(|s| [s.start.to_string(), s.end.to_string()]),
            matched: f.hits.len(),
            selected: (!f.hits.is_empty()).then(|| {
                let record = &table.hands[table.selected];
                Bookmark {
                    index: table.selected,
                    line: record.line,
                    id: record.id.clone(),
                    street: table.cursor.street,
                    action: table.cursor.action,
                }
            }),
        }
    }

    pub fn summary(&self, total: usize) -> String {
        let range = self.dates.as_ref().map_or_else(
            || "All dates".into(),
            |[start, end]| format!("{start} – {end}"),
        );
        format!("{range}   ·   {} of {total} shown", self.matched)
    }

    pub fn valid(&self, total: usize) -> bool {
        let c = &self.criteria;
        let short =
            |s: &str| !s.contains(['\n', '\r']) && s.chars().count() <= controls::SEARCH_LIMIT;
        if let Scope::Tag(tag) = &c.scope
            && (tag.trim().is_empty()
                || tag.chars().count() > annotations::NAME
                || tag.contains(char::is_control))
        {
            return false;
        }
        self.matched <= total
            && (self.matched == 0) == self.selected.is_none()
            && short(&self.query)
            && short(&c.note)
            && (c.board.empty()
                || (c.street != Some(Street::Preflop) && c.records != Records::Errors))
            && c.line.len() <= controls::MAX_STEPS
            && (!c.hero || !c.line.is_empty())
            && self
                .dates
                .as_ref()
                .is_none_or(|[a, b]| Date::parse(a).is_some() && Date::parse(b).is_some() && a <= b)
    }

    pub fn restore(
        &self,
        records: &[Record],
        marks: annotations::Book,
    ) -> Option<(Filter, Option<Hit>)> {
        let dates = match &self.dates {
            Some([a, b]) => Some(Span {
                start: Date::parse(a)?,
                end: Date::parse(b)?,
            }),
            None => None,
        };
        let mut filter = Filter {
            query: self.query.clone(),
            labels: self.criteria.labels(),
            criteria: self.criteria.clone(),
            dates,
            marks,
            reset_editor: true,
            ..Filter::default()
        };
        filter.reindex(records);
        if self.matched != filter.hits.len() {
            return None;
        }
        let Some(saved) = &self.selected else {
            return Some((filter, None));
        };
        let record = records.get(saved.index)?;
        if saved.id != record.id
            || saved.line != record.line
            || filter
                .hits
                .binary_search_by_key(&saved.index, |h| h.index)
                .is_err()
        {
            return None;
        }
        let cursor = Cursor {
            street: saved.street,
            action: saved.action,
        };
        match &record.outcome {
            Outcome::Replayed { hand } => {
                // An all-in runout can have a street with no action.
                if cursor.action >= hand.streets.get(cursor.street)?.actions.len().max(1) {
                    return None;
                }
            }
            Outcome::Error { .. } if cursor != Cursor::default() => return None,
            _ => {}
        }
        Some((
            filter,
            Some(Hit {
                index: saved.index,
                cursor,
            }),
        ))
    }
}
