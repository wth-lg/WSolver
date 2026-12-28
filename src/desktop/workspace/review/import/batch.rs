//! Each file replays independently. Only complete playable blocks cross a file boundary.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct List {
    pub text: String,
    pub records: Vec<Record>,
}

impl List {
    pub fn parse(source: Source, text: String) -> Self {
        Self {
            records: source.records(&text),
            text,
        }
    }

    fn join(
        source: Source,
        prefix: (&str, &[Record]),
        blocks: &[Block<'_>],
    ) -> Result<Self, &'static str> {
        let (original, old) = prefix;
        let mut text = original.to_owned();
        for block in blocks {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            if source == Source::Ohh
                && !text.is_empty()
                && !text.ends_with("\n\n")
                && !text.ends_with("\n\r\n")
            {
                text.push('\n');
            }
            if text.len() + block.text.len() > MAX_INPUT_BYTES {
                return Err("The combined list would exceed 1 MiB. Try fewer hands.");
            }
            text.push_str(block.text);
        }
        let list = Self::parse(source, text);
        // Old bytes are an unchanged prefix. Check the parser still sees the
        // same rows at the same lines before reusing any marks or requests.
        if list.records.len() != old.len() + blocks.len()
            || old.iter().zip(&list.records).any(|(a, b)| {
                a.line != b.line
                    || a.id != b.id
                    || a.identity() != b.identity()
                    || a.review.is_some() != b.review.is_some()
            })
            || list.records[old.len()..].iter().zip(blocks).any(|(r, b)| {
                r.review.is_none() || r.id != b.record.id || r.identity() != b.record.identity()
            })
        {
            return Err("The hand boundaries changed. Try complete hands or replace the list.");
        }
        Ok(list)
    }
}

#[derive(Clone, Copy)]
struct Block<'a> {
    record: &'a Record,
    text: &'a str,
    file: &'a str,
}

impl Block<'_> {
    fn matches(self, other: Self) -> bool {
        if self.record.ohh.is_some() {
            history::ohh::compare((self.record, self.file), (other.record, other.file))
                == Some(history::ohh::Duplicate::Repeat)
        } else {
            let separator = match self.record.identity() {
                Some(history::Identity::Acr(_)) => " - ",
                _ => ": ",
            };
            contents(self.text, separator).eq(contents(other.text, separator))
        }
    }
}

// Use replay's start lines, including rejected rows, instead of parsing headers again.
fn blocks<'a>(
    text: &'a str,
    records: &'a [Record],
) -> impl Iterator<Item = (history::Identity<'a>, Block<'a>)> {
    let mut lines = text.split_inclusive('\n');
    let mut offset = 0;
    let mut line = 1;
    let mut until = move |end| {
        for raw in lines.by_ref().take(end - line) {
            offset += raw.len();
        }
        line = end;
        offset
    };
    let mut start = until(records.first().map_or(1, |r| r.line));
    records.iter().enumerate().filter_map(move |(i, record)| {
        let end = records
            .get(i + 1)
            .map_or(text.len(), |next| until(next.line));
        let block = &text[start..end];
        start = end;
        let id = record.identity()?;
        // OHH duplicates retain the original spans for comparing to a prior file.
        let block = match &record.ohh {
            Some(source) => &text[source.bytes.clone()],
            None => block,
        };
        Some((
            id,
            Block {
                record,
                text: block,
                file: text,
            },
        ))
    })
}

// IDs already match. Compare the rest of the header and every nonblank line.
fn contents<'a>(text: &'a str, separator: &str) -> impl Iterator<Item = &'a str> {
    text.split_once(separator)
        .map_or(text, |(_, rest)| rest)
        .lines()
        .map(|line| line.trim().trim_start_matches('\u{feff}'))
        .filter(|line| !line.is_empty())
}

#[derive(Default)]
pub(super) struct Counts {
    pub new: usize,
    pub repeats: usize,
    pub conflicts: usize,
    pub rejected: usize,
}

pub(super) struct Preview {
    pub source: Source,
    pub rejection: Option<String>,
    pub acr: usize,
    pub files: Vec<Counts>,
    pub total: Counts,
    pub add: Option<Result<List, &'static str>>,
}

impl Preview {
    pub fn prepare(
        source: Source,
        files: Vec<String>,
        current: Option<(&str, &[Record])>,
    ) -> Result<(Self, List), &'static str> {
        let mut known = HashMap::new();
        if let Some((text, records)) = current {
            for (id, b) in blocks(text, records) {
                known.entry(id).or_insert(b);
            }
        }
        let mut inputs: Vec<_> = files
            .into_iter()
            .map(|text| List::parse(source, text))
            .collect();
        let mut first = HashSet::new();
        let mut replacement = Vec::new();
        let mut additions = Vec::new();
        let mut files = Vec::new();
        let mut total = Counts::default();
        for input in &inputs {
            let mut counts = Counts {
                rejected: input
                    .records
                    .iter()
                    .filter(|r| r.identity().is_none())
                    .count(),
                ..Counts::default()
            };
            for (id, b) in blocks(&input.text, &input.records) {
                if let Some(previous) = known.get(&id) {
                    if previous.matches(b) {
                        counts.repeats += 1;
                    } else {
                        counts.conflicts += 1;
                    }
                } else {
                    known.insert(id, b);
                    additions.push(b);
                    counts.new += 1;
                }
                if first.insert(id) {
                    replacement.push(b);
                }
            }
            total.new += counts.new;
            total.repeats += counts.repeats;
            total.conflicts += counts.conflicts;
            total.rejected += counts.rejected;
            files.push(counts);
        }
        let acr = first
            .iter()
            .filter(|id| matches!(id, history::Identity::Acr(_)))
            .count();
        let rejection = if replacement.is_empty() {
            inputs
                .first()
                .and_then(|list| list.records.first())
                .and_then(|row| match row.outcome {
                    Outcome::Error {
                        line_number,
                        message,
                    } => Some(format!("File 1, line {line_number} · {message}")),
                    _ => None,
                })
        } else {
            None
        };
        let add = current.map(|prefix| {
            if additions.is_empty() {
                Err("No new playable hands. Your current list is unchanged.")
            } else {
                List::join(source, prefix, &additions)
            }
        });
        let list = if inputs.len() == 1 {
            // Replacing from one file preserves the original error and duplicate rows.
            inputs.pop().unwrap()
        } else if replacement.is_empty() {
            // An empty string replays as one error. There is no list to install.
            List::default()
        } else {
            List::join(source, ("", &[]), &replacement)?
        };
        Ok((
            Self {
                source,
                rejection,
                acr,
                files,
                total,
                add,
            },
            list,
        ))
    }
}
