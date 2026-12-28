use super::Report;
use crate::table::{Action, Game, Menu, Node, Tree};
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::value::RawValue;

/// Copy this seven-player example into [price]. The alternative preserves all
/// 60 outside chips. Remove `alternate_outside` for a single calculation.
pub const BUBBLE: &str = r#"{
  "version": 1, "remaining": 7,
  "table": [
    {"id":"CO","stack":28}, {"id":"BTN","stack":22},
    {"id":"SB","stack":5}, {"id":"BB","stack":11}
  ],
  "button": "BTN", "blinds": [1,2], "uniform_ante": 1,
  "line": [
    {"seat":"CO","action":"fold","paid":0},
    {"seat":"BTN","action":{"raise_to":21},"paid":21},
    {"seat":"SB","action":"fold","paid":0}
  ],
  "hero": "BB",
  "outside": [
    {"id":"B1","stack":40}, {"id":"B2","stack":17}, {"id":"B3","stack":3}
  ],
  "alternate_outside": [20,20,20],
  "payouts": [80,48,32,24,16,10],
  "win_bp": 4200, "tie_bp": 400, "loss_bp": 5400
}"#;

/// Parse and price one version 1 JSON object of at most 8 KiB. See [BUBBLE].
/// Edit [Report::spot] and call [Spot::price] to replay a variation.
pub fn price(text: &str) -> Result<Report, String> {
    if text.len() > 8192 || !text.trim_start().starts_with('{') {
        return Err("Paste one tournament JSON object of at most 8 KiB.".into());
    }
    crate::from_json::<Spot>(text.as_bytes())?.price()
}

/// Clockwise table seats before forced bets, then idle players. All chip
/// amounts are whole ticks. Everyone must cover their own posts. Heads-up
/// the button posts the small blind, otherwise the next seat does.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub version: u8,
    /// Count every table and outside player, including folds.
    pub remaining: usize,
    #[serde(deserialize_with = "rows")]
    pub table: Vec<Seat>,
    pub button: String,
    /// Small and big blind in that order.
    pub blinds: [u32; 2],
    /// Each dealt seat pays this dead ante. Omit for zero.
    #[serde(default)]
    pub uniform_ante: u32,
    /// Voluntary actions in order up to but excluding the hero's decision.
    #[serde(deserialize_with = "rows")]
    pub line: Vec<Payment>,
    pub hero: String,
    #[serde(deserialize_with = "rows")]
    pub outside: Vec<Seat>,
    /// Replacement stacks in outside order, with the same count and sum.
    pub alternate_outside: Option<Vec<u32>>,
    /// Remaining prizes highest first, including any ties. Choose one whole
    /// unit such as cents or tickets. Omitted trailing places pay zero.
    pub payouts: Vec<u32>,
    /// Outright win, tie and loss in basis points, totaling 10,000.
    pub win_bp: u16,
    pub tie_bp: u16,
    pub loss_bp: u16,
}

/// Unique case-sensitive ID of 1–16 ASCII letters, digits, underscores or hyphens.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub id: String,
    pub stack: u32,
}

/// A fold, call (including a limp), check or raise. `raise_to` counts a
/// posted blind and excludes the ante. `paid` is only the new payment.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payment {
    pub seat: String,
    #[serde(serialize_with = "Play::serialize", deserialize_with = "action")]
    pub action: Action,
    pub paid: u32,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Action", rename_all = "snake_case")]
enum Play {
    Fold,
    Check,
    Call,
    RaiseTo(u32),
}

// Derived structs also accept positional arrays. Require named fields in pasted rows.
fn rows<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    Vec::<&RawValue>::deserialize(d)?
        .into_iter()
        .map(|row| {
            if !row.get().starts_with('{') {
                return Err(D::Error::custom(
                    "Use named fields for each seat and action.",
                ));
            }
            serde_json::from_str(row.get()).map_err(D::Error::custom)
        })
        .collect()
}

fn action<'de, D: Deserializer<'de>>(d: D) -> Result<Action, D::Error> {
    let raw = <&RawValue>::deserialize(d)?.get();
    let action = Play::deserialize(&mut serde_json::Deserializer::from_str(raw))
        .map_err(D::Error::custom)?;
    if raw.starts_with('{') && !matches!(action, Action::RaiseTo(_)) {
        return Err(D::Error::custom(
            "Only raise_to takes an amount. Use a string for other actions.",
        ));
    }
    Ok(action)
}

impl Spot {
    fn seat(&self, id: &str) -> Result<usize, String> {
        self.table
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| "Use a dealt seat ID for the button, hero and each action.".into())
    }

    pub(super) fn game(&self) -> Result<(Game, usize), String> {
        let n = self.table.len();
        if self.version != 1 {
            return Err("Use tournament call version 1.".into());
        }
        if !(2..=6).contains(&n)
            || self.outside.len() > 10 - n
            || self.remaining != n + self.outside.len()
        {
            return Err("Enter 2–6 dealt seats and count every player remaining, up to 10.".into());
        }
        if !(1..=self.remaining).contains(&self.payouts.len()) {
            return Err("Enter at least one prize and at most one per remaining player.".into());
        }
        let seats = self.table.iter().chain(&self.outside);
        for (i, seat) in seats.clone().enumerate() {
            if !(1..=16).contains(&seat.id.len())
                || !seat
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                || seats.clone().take(i).any(|other| other.id == seat.id)
            {
                return Err(
                    "Give each player a unique ID of 1–16 letters A–Z or a–z, digits, _ or -."
                        .into(),
                );
            }
        }
        if let Some(other) = &self.alternate_outside
            && (other.len() != self.outside.len()
                || other.iter().copied().map(u64::from).sum::<u64>()
                    != self.outside.iter().map(|s| u64::from(s.stack)).sum::<u64>())
        {
            return Err("Keep the same outside player count and total chips.".into());
        }
        if [self.win_bp, self.tie_bp, self.loss_bp]
            .into_iter()
            .map(u32::from)
            .sum::<u32>()
            != 10_000
        {
            return Err("Win, tie and loss must total 10,000 basis points.".into());
        }
        if self.line.len() > 3 * n {
            return Err("Supply only the preflop actions through at most two raises.".into());
        }
        let mut raises = Vec::new();
        for payment in &self.line {
            if let Action::RaiseTo(to) = payment.action {
                if raises.len() == 2 {
                    return Err("This price supports at most two raises.".into());
                }
                if to <= self.blinds[1] {
                    return Err(
                        "Raise to a street total above the big blind, excluding the ante.".into(),
                    );
                }
                raises.push(Menu {
                    to: vec![to],
                    all_in: false,
                });
            }
        }
        let game = Game {
            stacks: self.table.iter().map(|s| s.stack).collect(),
            button: self.seat(&self.button)?,
            small_blind: self.blinds[0],
            big_blind: self.blinds[1],
            ante: self.uniform_ante,
            raises,
            allow_limps: true,
        };
        Ok((game, self.seat(&self.hero)?))
    }

    pub(super) fn replay<'a>(&self, tree: &'a Tree) -> Result<Node<'a>, String> {
        let mut node = tree.root();
        for (i, payment) in self.line.iter().enumerate() {
            let seat = self.seat(&payment.seat)?;
            let next = node
                .play(seat, payment.action)
                .map_err(|_| match node.actor() {
                    None => format!("Remove action {}. Betting already ended.", i + 1),
                    Some(actor) if actor != seat => {
                        format!("Action {} belongs to {}.", i + 1, self.table[actor].id)
                    }
                    _ => format!(
                        "Action {} is illegal for {}. Check the move and street total.",
                        i + 1,
                        payment.seat
                    ),
                })?;
            let paid = next.bets()[seat] - node.bets()[seat];
            if payment.paid != paid {
                return Err(format!(
                    "At action {} enter {paid} new chips for {}.",
                    i + 1,
                    payment.seat
                ));
            }
            node = next;
        }
        Ok(node)
    }
}
