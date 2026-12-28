//! Each file replays independently. Only complete playable blocks cross a file boundary.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct List {
    pub text: String,
    pub records: Vec<Record>,
}

impl List {
    pub fn parse(text: String) -> Self {
        Self {
            records: history::replay(&text),
            text,
        }
    }

    fn join(prefix: (&str, &[Record]), blocks: &[Block<'_>]) -> Result<Self, &'static str> {
        let (original, old) = prefix;
        let mut text = original.to_owned();
        for block in blocks {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            if text.len() + block.text.len() > MAX_INPUT_BYTES {
                return Err("The combined list would exceed 1 MiB. Try fewer hands.");
            }
            text.push_str(block.text);
        }
        let list = Self::parse(text);
        // Old bytes are an unchanged prefix. Check the parser still sees the
        // same rows at the same lines before reusing any marks or requests.
        if list.records.len() != old.len() + blocks.len()
            || old.iter().zip(&list.records).any(|(a, b)| {
                a.line != b.line || a.id != b.id || a.review.is_some() != b.review.is_some()
            })
            || list.records[old.len()..]
                .iter()
                .zip(blocks)
                .any(|(r, b)| r.review.is_none() || r.id != b.record.id)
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
}

// Use replay's start lines, including rejected rows, instead of parsing headers again.
fn playable<'a>(text: &'a str, records: &'a [Record]) -> impl Iterator<Item = Block<'a>> {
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
        record.review.as_ref().map(|_| Block {
            record,
            text: block,
        })
    })
}

// IDs already match. Compare the rest of the header and every nonblank line.
fn contents(text: &str) -> String {
    let mut result = String::new();
    for line in text.split_once(": ").unwrap().1.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if !line.is_empty() {
            result.push_str(line);
            result.push('\n');
        }
    }
    result
}

#[derive(Default)]
pub(super) struct Counts {
    pub new: usize,
    pub repeats: usize,
    pub conflicts: usize,
    pub rejected: usize,
}

pub(super) struct Preview {
    pub files: Vec<Counts>,
    pub total: Counts,
    pub add: Option<Result<List, &'static str>>,
}

impl Preview {
    pub fn prepare(
        files: Vec<String>,
        current: Option<(&str, &[Record])>,
    ) -> Result<(Self, List), &'static str> {
        let mut known = HashMap::new();
        if let Some((text, records)) = current {
            for b in playable(text, records) {
                known
                    .entry(filter::number(b.record).unwrap())
                    .or_insert_with(|| contents(b.text));
            }
        }
        let mut inputs: Vec<_> = files.into_iter().map(List::parse).collect();
        let mut first = HashSet::new();
        let mut replacement = Vec::new();
        let mut additions = Vec::new();
        let mut files = Vec::new();
        let mut total = Counts::default();
        for input in &inputs {
            let mut counts = Counts {
                rejected: input.records.iter().filter(|r| r.review.is_none()).count(),
                ..Counts::default()
            };
            for b in playable(&input.text, &input.records) {
                let id = filter::number(b.record).unwrap();
                let value = contents(b.text);
                if let Some(previous) = known.get(id) {
                    if previous == &value {
                        counts.repeats += 1;
                    } else {
                        counts.conflicts += 1;
                    }
                } else {
                    known.insert(id, value);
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
        let add = current.map(|prefix| {
            if additions.is_empty() {
                Err("No new playable hands. Your current list is unchanged.")
            } else {
                List::join(prefix, &additions)
            }
        });
        let list = if inputs.len() == 1 {
            // Replacing from one file preserves the original error and duplicate rows.
            inputs.pop().unwrap()
        } else if replacement.is_empty() {
            // An empty string replays as one error. There is no list to install.
            List::default()
        } else {
            List::join(("", &[]), &replacement)?
        };
        Ok((Self { files, total, add }, list))
    }
}
