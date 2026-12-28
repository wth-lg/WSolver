//! Calendar days as printed in the first site timestamp. Never convert to machine time.
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() != 10
            || !s.bytes().enumerate().all(|(i, c)| match i {
                4 | 7 => c == b'-',
                _ => c.is_ascii_digit(),
            })
        {
            return None;
        }
        let date = Self {
            year: s[..4].parse().ok()?,
            month: s[5..7].parse().ok()?,
            day: s[8..].parse().ok()?,
        };
        (date.year > 0 && (1..=date.days()).contains(&date.day)).then_some(date)
    }

    fn days(self) -> u8 {
        match self.month {
            2 if self.year.is_multiple_of(400)
                || self.year.is_multiple_of(4) && !self.year.is_multiple_of(100) =>
            {
                29
            }
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => 0,
        }
    }

    pub fn week_end(mut self) -> Option<Self> {
        self.day += 6;
        if self.day > self.days() {
            self.day -= self.days();
            self.month += 1;
            if self.month == 13 {
                self.month = 1;
                self.year += 1;
            }
        }
        (self.year <= 9999).then_some(self)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug)]
pub struct Played {
    pub day: Date,
    pub zone: Option<String>,
}

impl Played {
    pub(super) fn header(game: &str) -> Option<Self> {
        let (_, stamp) = game.split_once(") - ")?;
        Self::timestamp(stamp)
    }

    pub(super) fn timestamp(stamp: &str) -> Option<Self> {
        let mut parts = stamp.split_ascii_whitespace();
        let day = parts.next()?;
        if day.len() != 10 || day.as_bytes()[4] != day.as_bytes()[7] {
            return None;
        }
        let day = Date::parse(&day.replace('/', "-"))?;
        // PokerStars can follow the local timestamp with a bracketed ET equivalent.
        let mut zone = parts.next();
        if let Some(clock) = zone.filter(|s| s.contains(':')) {
            let mut time = clock.split(':');
            for max in [23, 59, 59] {
                let n = time.next()?;
                if n.len() > 2
                    || !n.bytes().all(|c| c.is_ascii_digit())
                    || n.parse::<u8>().ok()? > max
                {
                    return None;
                }
            }
            if time.next().is_some() {
                return None;
            }
            zone = parts.next();
        }
        let zone = zone.filter(|s| {
            s.len() <= 16
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"+-:".contains(&c))
        });
        Some(Self {
            day,
            zone: zone.map(str::to_owned),
        })
    }
}
