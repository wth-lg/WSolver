//! Local PokerStars USD cash histories. Money is in cents, including signed
//! action deltas and hero profit. Only reconciled records contain a hand.
mod betting;
mod parse;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Record {
    pub line: usize,
    pub id: Option<String>,
    #[serde(flatten)]
    pub outcome: Outcome,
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
    pub hero_net: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Player {
    pub seat: u8,
    pub name: String,
    pub stack: i64,
    pub cards: Option<[String; 2]>,
    pub folded_on: Option<Street>,
    pub mucked: bool,
    pub invested: i64,
    pub collected: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Showdown {
    None,
    AllShown,
    Incomplete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

#[derive(Debug, Serialize)]
pub struct Frame {
    pub street: Street,
    pub board: Vec<String>,
    pub pot_start: i64,
    pub actions: Vec<Action>,
    pub pot_end: i64,
}

#[derive(Debug, Serialize)]
pub struct Action {
    pub seat: u8,
    pub kind: Kind,
    /// Outstanding price immediately before a decision. Blinds and returns have no price.
    pub to_call: Option<i64>,
    /// Incremental chips paid into the pot. A return is negative.
    pub amount: i64,
    pub pot_before: i64,
    pub pot_after: i64,
}

#[derive(Debug, Serialize)]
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
    let mut records = Vec::new();
    let mut block = Vec::new();
    for (index, raw) in input.lines().enumerate() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        if line.starts_with("PokerStars ") && !block.is_empty() {
            records.push(parse::record(&block));
            block.clear();
        }
        block.push((index + 1, line));
    }
    records.push(parse::record(&block));
    records
}
