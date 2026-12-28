//! OHH 1.4.9 USD NL Holdem cash with full blinds, one board and one gross pot.
//! Only the hero may have a private deal. The reader selects the all-in rules.
mod play;
mod wire;

use super::{Date, Outcome, Parsed, Played, Record as Row, betting::AllIns, review::Review};
use serde::{Deserialize, Serialize};
use wire::{Envelope, Header, Raw};

#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub network_name: String,
    pub site_name: String,
    pub game_number: String,
}

#[derive(Debug)]
pub struct Source {
    pub origin: Origin,
    pub start_date_utc: String,
    /// Range in the original UTF-8 input, excluding the BOM and blank separators.
    pub bytes: std::ops::Range<usize>,
    /// Later reconciled copies keep their provenance but cannot be graded.
    pub duplicate: Option<Duplicate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duplicate {
    Repeat,
    Conflict,
}

/// Pair each record with the original input passed to its reader. Compare
/// same-origin blocks, even for copies already rejected within another file.
pub fn compare((first, left): (&Row, &str), (next, right): (&Row, &str)) -> Option<Duplicate> {
    let (a, b) = (first.ohh.as_ref()?, next.ohh.as_ref()?);
    if a.origin != b.origin {
        return None;
    }
    let left = left.get(a.bytes.clone())?;
    let right = right.get(b.bytes.clone())?;
    Some(if contents(left).eq(contents(right)) {
        Duplicate::Repeat
    } else {
        Duplicate::Conflict
    })
}

// Both blocks already passed the strict reader. Ignore only JSON whitespace
// outside strings. Keep metadata and exact number spellings lost in replay.
fn contents(block: &str) -> impl Iterator<Item = u8> {
    let mut quoted = false;
    let mut escaped = false;
    block.bytes().filter(move |&byte| {
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            quoted = !quoted;
        }
        quoted || !byte.is_ascii_whitespace()
    })
}

/// Keep OHH identity separate from text archive keys.
#[derive(Debug, Serialize)]
pub struct Record {
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_date_utc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
    #[serde(flatten)]
    pub outcome: Outcome,
}

fn error(line: usize, line_number: usize, message: &'static str) -> Row {
    Row {
        line,
        id: None,
        ohh: None,
        played: None,
        review: None,
        outcome: Outcome::Error {
            line_number,
            message,
        },
    }
}

/// Preserve the replay JSON contract. Rejected records expose only diagnostics.
pub fn replay(input: &str) -> Vec<Record> {
    heads_up_finish_records(input)
        .into_iter()
        .map(|row| {
            let (origin, start_date_utc) = row
                .ohh
                .filter(|s| s.duplicate.is_none())
                .map(|s| (Some(s.origin), Some(s.start_date_utc)))
                .unwrap_or_default();
            Record {
                line: row.line,
                origin,
                start_date_utc,
                review: row.review,
                outcome: row.outcome,
            }
        })
        .collect()
}

/// Desktop OHH v1 copies depend on which rows qualified before deduplication.
pub fn records(input: &str) -> Vec<Row> {
    parse::<2>(input, AllIns::TwoDealt)
}

/// Desktop OHH v2 copies allow larger tables but require two dealt seats for all-ins.
pub fn table_records(input: &str) -> Vec<Row> {
    parse::<10>(input, AllIns::TwoDealt)
}

/// Allow a single-pot all-in after a larger table starts a street heads-up.
pub fn heads_up_finish_records(input: &str) -> Vec<Row> {
    parse::<10>(input, AllIns::HeadsUpStreet)
}

/// Up to 1 MiB and 1,024 blank-line-separated records. Keep the first
/// reconciled copy of each origin. Reject later copies in their own slots.
fn parse<const MAX: usize>(input: &str, all_ins: AllIns) -> Vec<Row> {
    if input.len() > wsolver::MAX_INPUT_BYTES {
        return vec![error(1, 1, "history exceeds 1 MiB")];
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let bom = input.len() - text.len();
    let mut records = Vec::new();
    let mut start = None;
    let mut offset = 0;
    for (index, line) in text.split_inclusive('\n').chain([""]).enumerate() {
        if line.trim_matches([' ', '\t', '\r', '\n']).is_empty() {
            if let Some((at, number, end)) = start
                && offset >= end
            {
                records.push(record::<MAX>(&text[at..offset], number, bom + at, all_ins));
                start = None;
            }
        } else if start.is_none() {
            if records.len() == 1024 {
                records.push(error(
                    index + 1,
                    index + 1,
                    "stopped at the 1024 hand limit",
                ));
                break;
            }
            // Protect internal blank lines in pretty JSON. For malformed JSON
            // recover at the next blank separator, never at braces in strings.
            let mut stream = serde_json::Deserializer::from_str(&text[offset..]).into_iter::<Raw>();
            let len = if matches!(stream.next(), Some(Ok(_))) {
                stream.byte_offset()
            } else {
                0
            };
            start = Some((offset, index + 1, offset + len));
        }
        offset += line.len();
    }
    if records.is_empty() {
        records.push(error(1, 1, "expected an OHH hand"));
    }
    for (index, first) in super::duplicates(&records) {
        let duplicate = compare((&records[first], input), (&records[index], input));
        let row = &mut records[index];
        if let Some(source) = &mut row.ohh {
            source.duplicate = duplicate;
        }
        row.review = None;
        row.outcome = Outcome::Error {
            line_number: row.line,
            message: "duplicate OHH network, site and game number",
        };
    }
    records
}

fn record<const MAX: usize>(text: &str, line: usize, offset: usize, all_ins: AllIns) -> Row {
    let mut at = Location {
        text,
        first: line,
        line,
        breaks: text.match_indices('\n').map(|(i, _)| i).collect(),
    };
    let result = (|| {
        let Envelope { ohh } = at.decode(text.trim_start_matches([' ', '\t']))?;
        let header: Header<MAX> = at.decode(ohh.get())?;
        if ![
            &header.network_name,
            &header.site_name,
            &header.game_number,
            &header.table_name,
        ]
        .into_iter()
        .all(|s| label(s))
        {
            return Err("invalid network, site, game number or table name");
        }
        let day =
            utc(&header.start_date_utc).ok_or("expected a valid UTC timestamp ending in Z")?;
        let hand = play::hand(&header, &mut at, all_ins)?;
        let origin = Origin {
            network_name: header.network_name,
            site_name: header.site_name,
            game_number: header.game_number,
        };
        Ok(Row {
            line,
            id: None,
            ohh: Some(Box::new(Source {
                origin,
                start_date_utc: header.start_date_utc,
                bytes: offset..offset + text.len(),
                duplicate: None,
            })),
            played: Some(Played {
                day,
                zone: Some("UTC".into()),
            }),
            review: Some(Review::from_hand(&hand)),
            outcome: Outcome::Replayed { hand },
        })
    })();
    result.unwrap_or_else(|message| error(line, at.line, message))
}

fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
}

fn utc(s: &str) -> Option<Date> {
    let (day, time) = s.strip_suffix('Z')?.split_once('T')?;
    let day = Date::parse(day)?;
    let mut parts = time.split(':');
    ([24, 60, 60].into_iter().all(|end| {
        parts.next().is_some_and(|n| {
            n.len() == 2
                && n.bytes().all(|c| c.is_ascii_digit())
                && n.parse::<u8>().is_ok_and(|v| v < end)
        })
    }) && parts.next().is_none())
    .then_some(day)
}

// Borrowed JSON fragments point into this hand. Attribute ledger errors to
// the relevant object even when the producer places the pot before the rounds.
struct Location<'a> {
    text: &'a str,
    first: usize,
    line: usize,
    breaks: Vec<usize>,
}

impl<'a> Location<'a> {
    fn decode<T: Deserialize<'a>>(&mut self, text: &'a str) -> Parsed<T> {
        let offset = text.as_ptr() as usize - self.text.as_ptr() as usize;
        self.line = self.first + self.breaks.partition_point(|&n| n < offset);
        if !text.starts_with('{') {
            return Err("expected a JSON object, one wrapped OHH hand per record");
        }
        serde_json::from_str(text).map_err(|err| {
            self.line += err.line().saturating_sub(1);
            let message = err.to_string();
            if err.is_eof() {
                "incomplete OHH record"
            } else if message.starts_with("duplicate field") {
                "duplicate OHH field"
            } else if message.starts_with("unknown field") {
                "unsupported OHH field or money feature"
            } else if message.starts_with(wire::MONEY) {
                wire::MONEY
            } else if message.starts_with(wire::ONE_POT) {
                wire::ONE_POT
            } else if message.starts_with("trailing characters") {
                "separate OHH records with a blank line"
            } else if err.is_syntax() {
                "invalid OHH JSON"
            } else {
                "invalid or missing OHH field"
            }
        })
    }
}
