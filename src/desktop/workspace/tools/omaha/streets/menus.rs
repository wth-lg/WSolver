//! One editor cell. Keep a single percentage (including zero) as a JSON
//! number so existing games retain their exact version-one representation.
use serde::{Deserialize, Serialize};
use wsolver::pot_limit::{Game, Menu, Round};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Sizes {
    One(u8),
    Two([u8; 2]),
    Three([u8; 3]),
}

impl Sizes {
    pub fn parse(text: &str, raise: bool) -> Result<Self, &'static str> {
        let mut values = [0; 3];
        let mut count = 0;
        for item in text.split(',') {
            if raise && count == 2 {
                return Err("Enter at most 2 raises.");
            }
            if count == 3 {
                return Err("Enter at most 3 bets.");
            }
            let item = item.trim();
            let number = item.strip_suffix('%').unwrap_or(item).trim_end();
            let pct = number
                .parse::<u8>()
                .ok()
                .filter(|&n| n <= 100 && number.bytes().all(|b| b.is_ascii_digit()))
                .ok_or("Use whole percentages from 1 to 100, or 0 for off.")?;
            if count != 0 && (pct == 0 || values[0] == 0) {
                return Err("Use 0 alone to switch this off.");
            }
            if values[..count].contains(&pct) {
                return Err("Enter each size only once.");
            }
            values[count] = pct;
            count += 1;
        }
        Ok(match count {
            1 => Self::One(values[0]),
            2 => Self::Two([values[0], values[1]]),
            _ => Self::Three(values),
        })
    }

    pub fn values(&self) -> &[u8] {
        match self {
            Self::One(0) => &[],
            Self::One(n) => std::slice::from_ref(n),
            Self::Two(v) => v,
            Self::Three(v) => v,
        }
    }

    pub fn text(&self) -> String {
        percentages(self.values())
    }
}

pub(super) fn percentages(values: &[u8]) -> String {
    if values.is_empty() {
        "0".into()
    } else {
        values
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub(super) fn round([oop, ip, raise]: [Sizes; 3]) -> Round {
    let menu = |sizes: Sizes| Menu {
        percent: sizes.values().to_vec(),
        all_in: false,
    };
    Round {
        open: [menu(oop), menu(ip)],
        raise: [menu(raise), menu(raise)],
        max_raises: u8::from(!raise.values().is_empty()),
    }
}

pub(super) fn several(game: &Game) -> bool {
    [&game.flop, &game.turn, &game.river]
        .into_iter()
        .any(|round| {
            round
                .open
                .iter()
                .chain(&round.raise)
                .any(|m| m.percent.len() > 1)
        })
}
