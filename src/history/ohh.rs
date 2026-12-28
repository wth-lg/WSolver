//! Replay-only OHH 1.4.9. Two dealt seats, ordinary USD NL Holdem blinds,
//! one board and one gross pot. Only the hero may have a private deal.
mod play;
mod wire;

use super::{Date, Outcome, Parsed, review::Review};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wire::{Envelope, Header, Raw};

#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub network_name: String,
    pub site_name: String,
    pub game_number: String,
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

impl Record {
    fn error(line: usize, line_number: usize, message: &'static str) -> Self {
        Self {
            line,
            origin: None,
            start_date_utc: None,
            review: None,
            outcome: Outcome::Error {
                line_number,
                message,
            },
        }
    }
}

/// Up to 1 MiB and 1,024 blank-line-separated records. Keep the first
/// reconciled copy of each origin. Reject later copies in their own slots.
pub fn replay(input: &str) -> Vec<Record> {
    if input.len() > wsolver::MAX_INPUT_BYTES {
        return vec![Record::error(1, 1, "history exceeds 1 MiB")];
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut records = Vec::new();
    let mut seen = HashSet::new();
    let mut start = None;
    let mut offset = 0;
    for (index, line) in text.split_inclusive('\n').chain([""]).enumerate() {
        if line.trim_matches([' ', '\t', '\r', '\n']).is_empty() {
            if let Some((at, number, end)) = start
                && offset >= end
            {
                records.push(record(&text[at..offset], number, &mut seen));
                start = None;
            }
        } else if start.is_none() {
            if records.len() == 1024 {
                records.push(Record::error(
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
        records.push(Record::error(1, 1, "expected an OHH hand"));
    }
    records
}

fn record(text: &str, line: usize, seen: &mut HashSet<Origin>) -> Record {
    let mut at = Location {
        text,
        first: line,
        line,
        breaks: text.match_indices('\n').map(|(i, _)| i).collect(),
    };
    let result = (|| {
        let Envelope { ohh } = at.decode(text.trim_start_matches([' ', '\t']))?;
        let header: Header = at.decode(ohh.get())?;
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
        if !utc(&header.start_date_utc) {
            return Err("expected a valid UTC timestamp ending in Z");
        }
        let hand = play::hand(&header, &mut at)?;
        let origin = Origin {
            network_name: header.network_name,
            site_name: header.site_name,
            game_number: header.game_number,
        };
        if !seen.insert(origin.clone()) {
            at.line = line;
            return Err("duplicate OHH network, site and game number");
        }
        Ok(Record {
            line,
            origin: Some(origin),
            start_date_utc: Some(header.start_date_utc),
            review: Some(Review::from_hand(&hand)),
            outcome: Outcome::Replayed { hand },
        })
    })();
    result.unwrap_or_else(|message| Record::error(line, at.line, message))
}

fn label(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.trim() == s && !s.chars().any(char::is_control)
}

fn utc(s: &str) -> bool {
    let Some((day, time)) = s.strip_suffix('Z').and_then(|t| t.split_once('T')) else {
        return false;
    };
    let mut parts = time.split(':');
    Date::parse(day).is_some()
        && [24, 60, 60].into_iter().all(|end| {
            parts.next().is_some_and(|n| {
                n.len() == 2
                    && n.bytes().all(|c| c.is_ascii_digit())
                    && n.parse::<u8>().is_ok_and(|v| v < end)
            })
        })
        && parts.next().is_none()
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
