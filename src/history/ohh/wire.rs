//! Strict OHH 1.4.9 subset. Unknown fields may change the money in play.
use serde::{Deserialize, Deserializer, de::Error};
use serde_json::value::RawValue;

pub(super) type Raw<'a> = &'a RawValue;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope<'a> {
    #[serde(borrow)]
    pub ohh: Raw<'a>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Header<'a> {
    pub spec_version: String,
    #[serde(rename = "internal_version")]
    _internal_version: Option<String>,
    pub network_name: String,
    pub site_name: String,
    pub game_number: String,
    pub start_date_utc: String,
    pub table_name: String,
    pub table_size: u8,
    pub dealer_seat: u8,
    pub currency: String,
    pub game_type: String,
    pub tournament: Option<bool>,
    pub flags: Option<Vec<String>>,
    pub small_blind_amount: Cents,
    pub big_blind_amount: Cents,
    pub ante_amount: Option<Cents>,
    pub hero_player_id: Option<u32>,
    #[serde(borrow)]
    pub bet_limit: Raw<'a>,
    #[serde(borrow)]
    pub players: [Raw<'a>; 2],
    #[serde(borrow)]
    pub rounds: Vec<Raw<'a>>,
    #[serde(borrow)]
    pub pots: [Raw<'a>; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Limit {
    pub bet_type: String,
    pub bet_cap: Option<Cents>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Seat {
    pub id: u32,
    pub seat: u8,
    pub name: String,
    pub starting_stack: Cents,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Round<'a> {
    pub id: u8,
    pub street: String,
    pub cards: Option<Vec<String>>,
    #[serde(borrow)]
    pub actions: Vec<Raw<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    pub action_number: u32,
    pub player_id: u32,
    pub action: String,
    pub amount: Option<Cents>,
    pub is_allin: Option<bool>,
    pub cards: Option<[String; 2]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pot<'a> {
    pub number: u8,
    pub amount: Cents,
    pub rake: Option<Cents>,
    #[serde(borrow)]
    pub player_wins: Vec<Raw<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Win {
    pub player_id: u32,
    pub win_amount: Cents,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Cents(pub u32);

pub(super) const MONEY: &str = "expected nonnegative USD in whole cents without exponents";

impl<'de> Deserialize<'de> for Cents {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        let text = <&RawValue>::deserialize(de)?.get();
        let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
        let frac = frac.trim_end_matches('0');
        if frac.len() > 2 || !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err(D::Error::custom(MONEY));
        }
        let mut cents = whole.parse::<u32>().map_err(|_| D::Error::custom(MONEY))?;
        for digit in frac.bytes().chain(*b"00").take(2) {
            cents = cents
                .checked_mul(10)
                .and_then(|n| n.checked_add(u32::from(digit - b'0')))
                .ok_or_else(|| D::Error::custom(MONEY))?;
        }
        Ok(Self(cents))
    }
}
