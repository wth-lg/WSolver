//! Two-column input for the exact tournament calculator. Parsing a table
//! identifies who each amount belongs to. Every amount still needs review.
//! Chip counts use whole chips. Prize totals use integer cents.

pub mod layout;
#[cfg(target_os = "macos")]
pub mod picture;
#[cfg(target_os = "macos")]
pub mod vision;

pub const MAX_BYTES: usize = 4096;
pub const MAX_CELL: usize = 32;
pub const LIST_BYTES: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Stacks,
    Prizes,
}

#[derive(Debug)]
pub struct Row {
    /// One-based seat or first place paid this amount.
    pub first: u8,
    /// Inclusive. A range is allowed for prizes only.
    pub last: u8,
    pub original: String,
}

#[derive(Debug)]
pub struct Sheet {
    kind: Kind,
    rows: Vec<Row>,
}

#[derive(Debug)]
pub struct List {
    pub kind: Kind,
    /// Expanded to one whole chip or cent amount per position.
    pub values: Vec<u64>,
    pub total: u64,
    /// Comma-delimited chip or dollar amounts for the exact calculator.
    pub text: String,
}

impl Kind {
    /// Parse a value without rounding, interpreting a unit suffix or
    /// guessing which missing punctuation the author intended.
    pub fn amount(self, text: &str) -> Result<u64, &'static str> {
        let error = match self {
            Self::Stacks => "Use 1 to 1,000,000,000 whole chips.",
            Self::Prizes => "Enter 0 to 999,999,999.99 with a decimal point for cents.",
        };
        if text.len() > MAX_CELL {
            return Err(error);
        }
        let mut text = text.trim();
        if self == Self::Prizes {
            text = text
                .strip_prefix('$')
                .or_else(|| text.strip_prefix("USD "))
                .unwrap_or(text)
                .trim_start();
        }
        let (whole, cents) = match text.split_once('.') {
            Some((w, d)) if self == Self::Prizes && (1..=2).contains(&d.len()) && digits(d) => (
                w,
                d.parse::<u64>().map_err(|_| error)? * if d.len() == 1 { 10 } else { 1 },
            ),
            Some(_) => return Err(error),
            None => (text, 0),
        };
        let mut groups = whole.split(',');
        let first = groups.next().unwrap_or("");
        if !digits(first)
            || (first.len() > 1 && first.starts_with('0'))
            || (whole.contains(',')
                && (first.len() > 3 || first == "0" || !groups.all(|s| s.len() == 3 && digits(s))))
        {
            return Err(error);
        }
        let value = whole.replace(',', "").parse::<u64>().map_err(|_| error)?;
        match self {
            Self::Stacks if (1..=1_000_000_000).contains(&value) => Ok(value),
            Self::Prizes if value < 1_000_000_000 => Ok(100 * value + cents),
            _ => Err(error),
        }
    }

    pub fn format(self, value: u64) -> String {
        match self {
            Self::Stacks => value.to_string(),
            Self::Prizes if value.is_multiple_of(100) => (value / 100).to_string(),
            Self::Prizes => format!("{}.{:02}", value / 100, value % 100),
        }
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn ordinal(s: &str, kind: Kind) -> Option<u8> {
    let s = s.strip_prefix('#').unwrap_or(s);
    let stop = s.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=2).contains(&stop) {
        return None;
    }
    let n = s[..stop].parse().ok()?;
    if !(1..=10).contains(&n) {
        return None;
    }
    let suffix = match n {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    };
    (matches!(&s[stop..], "" | ".")
        || kind == Kind::Prizes && s[stop..].eq_ignore_ascii_case(suffix))
    .then_some(n)
}

pub(super) fn header(left: &str, right: &str) -> Option<Kind> {
    let key = left.trim().to_ascii_lowercase();
    let label = right
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    match (key.as_str(), label.as_str()) {
        (
            "place" | "rank" | "position" | "pos" | "#",
            "prize" | "prizes" | "payout" | "payouts" | "prize usd" | "payout usd" | "prize ($)"
            | "payout ($)" | "prize (usd)" | "payout (usd)",
        ) => Some(Kind::Prizes),
        (
            "seat" | "seat #" | "#",
            "chips" | "stack" | "stacks" | "stack chips" | "stack (chips)",
        ) => Some(Kind::Stacks),
        _ => None,
    }
}

fn pair(line: &str) -> Option<(&str, &str)> {
    if let Some((a, b)) = line.split_once(['\t', '|']) {
        return (!b.contains(['\t', '|'])).then_some((a.trim(), b.trim()));
    }
    let (first, rest) = line.split_once(char::is_whitespace)?;
    let rest = rest.trim_start();
    if header(first, rest).is_none()
        && ["seat", "place", "rank"]
            .iter()
            .any(|s| first.eq_ignore_ascii_case(s))
    {
        let (number, value) = rest.split_once(char::is_whitespace)?;
        Some((
            &line[..line.len() - rest.len() + number.len()],
            value.trim_start(),
        ))
    } else {
        Some((first, rest))
    }
}

impl Sheet {
    /// Paste a header and one line per seat or prize band.
    ///
    /// ```
    /// use wsolver::icm::sheet::Sheet;
    /// let draft = Sheet::parse("Place   Prize\n1st   $60\n2-3   $20")?;
    /// let list = draft.check(&["60", "20"])?;
    /// assert_eq!(list.text, "60,20,20");
    /// assert_eq!(list.total, 10_000);
    /// # Ok::<(),String>(())
    /// ```
    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_BYTES {
            return Err("Use a short table up to 4 KiB.".into());
        }
        let mut lines = text
            .lines()
            .map(|s| s.trim_matches(' '))
            .filter(|s| !s.is_empty());
        let kind = lines
            .next()
            .and_then(pair)
            .and_then(|(a, b)| header(a, b))
            .ok_or("Start with Place and Payout or Seat and Chips in two columns.")?;
        let items = lines
            .map(|line| pair(line).ok_or("Use just two columns in every row."))
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_pairs(kind, items)
    }

    pub(super) fn from_pairs(kind: Kind, pairs: Vec<(&str, &str)>) -> Result<Self, String> {
        let mut rows = Vec::new();
        let mut next = 1;
        for (label, amount) in pairs {
            let key = match label.split_once(char::is_whitespace) {
                Some((prefix, n))
                    if (kind == Kind::Stacks && prefix.eq_ignore_ascii_case("seat"))
                        || (kind == Kind::Prizes
                            && ["place", "rank"]
                                .iter()
                                .any(|s| prefix.eq_ignore_ascii_case(s))) =>
                {
                    n.trim()
                }
                _ => label,
            };
            let (first, last) = match key.split_once(['-', '–']) {
                Some((a, b)) if kind == Kind::Prizes => {
                    (ordinal(a.trim(), kind), ordinal(b.trim(), kind))
                }
                _ => {
                    let n = ordinal(key, kind);
                    (n, n)
                }
            };
            let Some((first, last)) = first.zip(last).filter(|&(a, b)| a == next && a <= b) else {
                return Err(format!(
                    "Expected {} {next}. Include each number once in order, up to 10.",
                    if kind == Kind::Stacks {
                        "seat"
                    } else {
                        "place"
                    }
                ));
            };
            if amount.is_empty() || amount.len() > MAX_CELL || amount.chars().any(char::is_control)
            {
                return Err(format!(
                    "Check the amount on row {first}. Use 1 to {MAX_CELL} characters."
                ));
            }
            rows.push(Row {
                first,
                last,
                original: amount.into(),
            });
            next = last + 1;
        }
        if rows.is_empty() || kind == Kind::Stacks && rows.len() < 2 {
            return Err("Supply at least two stacks or one payout.".into());
        }
        Ok(Self { kind, rows })
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Validate one reviewed amount per source row. Check the resulting
    /// list with the other column via [super::calculate] before use.
    pub fn check(&self, reviewed: &[impl AsRef<str>]) -> Result<List, String> {
        if reviewed.len() != self.rows.len() {
            return Err("Review every row before using this list.".into());
        }
        let mut values = Vec::new();
        for (row, text) in self.rows.iter().zip(reviewed) {
            let value = self
                .kind
                .amount(text.as_ref())
                .map_err(|e| format!("Row {}. {e}", row.first))?;
            if self.kind == Kind::Prizes && values.last().is_some_and(|&p| p < value) {
                return Err(format!(
                    "Prize {} is larger than the previous prize.",
                    row.first
                ));
            }
            values.extend((row.first..=row.last).map(|_| value));
        }
        let text = values
            .iter()
            .map(|&v| self.kind.format(v))
            .collect::<Vec<_>>()
            .join(",");
        if text.len() > LIST_BYTES {
            return Err("This list exceeds the 100-byte limit in Exact ICM.".into());
        }
        Ok(List {
            kind: self.kind,
            total: values.iter().sum(),
            values,
            text,
        })
    }
}
