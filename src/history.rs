//! Local dollar cash histories. Hands use cents. Review uses big blinds.
//! Only reconciled records contain a hand and review.
mod acr;
pub mod analysis;
pub mod batch;
mod betting;
pub(crate) mod board;
mod date;
pub use date::{Date, Played};
pub mod ohh;
mod parse;
mod pokercraft;
pub mod review;
mod settlement;

use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct Record {
    pub line: usize,
    /// English hand number with its source prefix. ACR adds "ACR" to
    /// distinguish its digits from Stars. OHH uses a separate source tuple.
    pub id: Option<String>,
    #[serde(skip)]
    pub ohh: Option<Box<ohh::Source>>,
    /// Header-local day for Review. Keep the existing replay JSON unchanged.
    #[serde(skip)]
    pub played: Option<Played>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<review::Review>,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Identity<'a> {
    English(&'a str),
    Acr(&'a str),
    Ohh(&'a ohh::Origin),
}

pub(crate) fn text_identity(id: &str) -> Identity<'_> {
    match id.strip_prefix("ACR") {
        Some(number) => Identity::Acr(number.trim_start_matches('0')),
        None => Identity::English(id.trim_start_matches('0')),
    }
}

impl Record {
    /// Only reconciled rows participate, including recognized OHH duplicates.
    pub fn identity(&self) -> Option<Identity<'_>> {
        if let Some(source) = &self.ohh {
            return Some(Identity::Ohh(&source.origin));
        }
        self.review.as_ref()?;
        self.id.as_deref().map(text_identity)
    }
}

/// Map each reconciled duplicate's row index to the first playable copy.
/// Malformed records neither reserve an identity nor count as repeats.
pub fn duplicates(records: &[Record]) -> HashMap<usize, usize> {
    let mut first = HashMap::new();
    let mut repeated = HashMap::new();
    for (i, record) in records.iter().enumerate() {
        let Some(id) = record.identity() else {
            continue;
        };
        if let Some(&original) = first.get(&id) {
            repeated.insert(i, original);
        } else if record.review.is_some() {
            first.insert(id, i);
        }
    }
    repeated
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Replayed {
        hand: Hand,
    },
    Error {
        line_number: usize,
        message: &'static str,
    },
}

#[derive(Debug, Serialize)]
pub struct Hand {
    pub table: String,
    pub button: u8,
    pub currency: &'static str,
    pub small_blind: i64,
    pub big_blind: i64,
    pub players: Vec<Player>,
    pub hero: Option<u8>,
    pub streets: Vec<Frame>,
    pub showdown: Showdown,
    pub total_pot: i64,
    pub rake: i64,
    /// A separate table charge. Player collections already exclude both fees.
    #[serde(skip_serializing_if = "no_fee")]
    pub jackpot_fee: i64,
    pub hero_net: Option<i64>,
}

fn no_fee(value: &i64) -> bool {
    *value == 0
}

impl Hand {
    pub fn net_pot(&self) -> i64 {
        self.total_pot - self.rake - self.jackpot_fee
    }
}

#[derive(Debug, Serialize)]
pub struct Player {
    pub seat: u8,
    pub name: String,
    pub stack: i64,
    pub cards: Option<[String; 2]>,
    pub folded_on: Option<Street>,
    pub disclosure: Disclosure,
    pub invested: i64,
    pub collected: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disclosure {
    Unreported,
    Shown,
    Mucked,
    NotShown,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Showdown {
    None,
    AllShown,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Frame {
    pub street: Street,
    pub board: Vec<String>,
    pub pot_start: i64,
    pub actions: Vec<Action>,
    pub pot_end: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Action {
    pub seat: u8,
    pub kind: Kind,
    /// True when the payment exhausts this player's stack, before any return.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub all_in: bool,
    /// Price to continue, capped by the chips behind. Blinds and returns have no price.
    pub to_call: Option<i64>,
    /// Incremental chips paid into the pot. A return is negative.
    pub amount: i64,
    pub pot_before: i64,
    pub pot_after: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case", tag = "type")]
pub enum Kind {
    SmallBlind,
    BigBlind,
    Check,
    Bet,
    Call,
    Raise { to: i64 },
    Fold,
    Return,
}

type Parsed<T> = Result<T, &'static str>;

/// Import independently so an invalid block cannot change a neighboring hand.
pub fn replay(input: &str) -> Vec<Record> {
    records(input, Awards::Current)
}

#[derive(Clone, Copy)]
enum Awards {
    Current,
    BeforeShownCheck,
}

/// Only for checking saved marks and bookmarks. Review must install a fresh strict replay.
pub(crate) fn validate_saved_view<T>(input: &str, validate: impl FnOnce(&[Record]) -> T) -> T {
    validate(&records(input, Awards::BeforeShownCheck))
}

fn records(input: &str, awards: Awards) -> Vec<Record> {
    if input.len() > wsolver::MAX_INPUT_BYTES {
        return vec![Record {
            line: 1,
            id: None,
            ohh: None,
            played: None,
            review: None,
            outcome: Outcome::Error {
                line_number: 1,
                message: "history exceeds 1 MiB",
            },
        }];
    }
    let mut records = Vec::new();
    let mut block = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if !block.is_empty()
            && (line.starts_with("PokerStars ")
                || line.starts_with("Poker Hand #")
                || ((line.starts_with("Hand #") || line.starts_with("Game Hand #"))
                    && line.contains(" - ")))
        {
            records.push(parse::record(&block, awards));
            block.clear();
        }
        block.push((index + 1, line));
    }
    records.push(parse::record(&block, awards));
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../examples/replay.txt");

    #[test]
    fn rejects_a_balanced_pot_paid_to_the_weaker_shown_hand() {
        let input = include_str!("../examples/all-in.txt");
        let wrong = input.replace("Hero collected $19", "Ash collected $19");
        assert!(matches!(replay(input)[0].outcome, Outcome::Replayed { .. }));
        assert!(matches!(replay(&wrong)[0].outcome, Outcome::Error { .. }));
    }

    #[test]
    fn short_call_returns_only_the_excess_and_closes_betting() {
        let input = include_str!("../examples/all-in.txt");
        let records = replay(input);
        let Outcome::Replayed { hand } = &records[1].outcome else {
            panic!("{:?}", records[1]);
        };
        let flop = &hand.streets[1];
        assert_eq!(flop.actions[1].to_call, Some(300));
        assert_eq!(
            (flop.actions[1].amount, flop.actions[2].amount),
            (300, -500)
        );
        assert_eq!(hand.total_pot, 1000);
        assert!(hand.streets[2..].iter().all(|s| s.actions.is_empty()));
        assert_eq!(records[1].review.as_ref().unwrap().decisions.len(), 1);
        for replacement in [
            "($4.99) returned to Ash",
            "($5) returned to Ash\nHero: checks",
        ] {
            let bad = replay(&input.replace("($5) returned to Ash", replacement));
            assert!(matches!(bad[1].outcome, Outcome::Error { .. }));
        }
    }

    #[test]
    fn counts_only_new_chips_and_subtracts_returns() {
        let records = replay(SAMPLE);
        let Outcome::Replayed { hand } = &records[0].outcome else {
            panic!("{:?}", records[0]);
        };
        assert_eq!(
            hand.streets.iter().map(|s| s.pot_end).collect::<Vec<_>>(),
            [90, 290, 290, 590]
        );
        assert_eq!(hand.hero_net, Some(285));
        let Outcome::Replayed { hand } = &records[1].outcome else {
            panic!("{:?}", records[1]);
        };
        let actions = &hand.streets[0].actions;
        assert_eq!((actions[3].to_call, actions[3].amount), (Some(20), 80));
        assert_eq!((actions[5].amount, hand.total_pot), (-60, 60));
        assert_eq!(hand.hero_net, Some(-30));
    }

    #[test]
    fn rejects_conflicts_without_losing_the_next_hand() {
        for (from, to) in [
            ("calls $0.25", "calls $0.24"),
            ("Total pot $5.90", "Total pot $5.91"),
            ("River: mucks hand", "River: shows [Ad Qd]"),
            ("[As Kd]", "[Ac Kd]"),
        ] {
            let records = replay(&SAMPLE.replacen(from, to, 1));
            assert!(matches!(records[0].outcome, Outcome::Error { .. }));
            assert!(matches!(records[1].outcome, Outcome::Replayed { .. }));
        }
    }
}
