//! Hypothetical USD settlement for one final call. Never read the recorded
//! answer, later cards, awards or rake to price it.
use crate::history::{Hand, Kind, Street, parse::cents};
use chop_solver::{
    cards::{Card, parse_card},
    eval::evaluate,
    range::parse_range,
};
use std::{cmp::Ordering, collections::BTreeMap};

const LEDGER: &str = "The two contributions do not reconcile with this price.";
pub(crate) const RANGE_LIMIT: usize = 4096;

pub(crate) struct River {
    pub board: [Card; 5],
    pub hero: [Card; 2],
    pub hero_seat: u8,
    pub first_seat: u8,
    pub pot: i64,
    pub call: i64,
    pub refund: i64,
    pub contested: i64,
}

impl River {
    /// Only accept reconciled single-board exports from history::replay.
    pub fn at(hand: &Hand, index: usize) -> Result<Self, &'static str> {
        if hand.currency != "USD" || hand.small_blind <= 0 || hand.big_blind <= hand.small_blind {
            return Err("Choose a USD cash hand with known blinds.");
        }
        let [preflop, flop, turn, river] = hand.streets.as_slice() else {
            return Err("Choose a river decision.");
        };
        if river.street != Street::River || river.board.len() != 5 {
            return Err("A full river board is required.");
        }
        let (prefix, rest) = river.actions.split_at_checked(index).ok_or(LEDGER)?;
        let action = rest
            .first()
            .ok_or("No river betting on an all-in runout.")?;
        if hand.hero != Some(action.seat) || action.to_call.is_none_or(|p| p <= 0) {
            return Err("Select your river action facing an all-in bet or raise.");
        }

        // Follow all chips through the turn, including those of players who folded.
        // Reconstruct the live seats without looking at any final player status.
        let mut live = super::street_order(hand);
        let mut pot = 0i64;
        for frame in [preflop, flop, turn] {
            if pot != frame.pot_start {
                return Err(LEDGER);
            }
            for step in &frame.actions {
                let i = live
                    .iter()
                    .position(|(p, _)| p.seat == step.seat)
                    .ok_or(LEDGER)?;
                if step.pot_before != pot || step.amount < 0 || step.amount > live[i].1 {
                    return Err(LEDGER);
                }
                pot = pot.checked_add(step.amount).ok_or(LEDGER)?;
                live[i].1 -= step.amount;
                if matches!(step.kind, Kind::Fold) {
                    live.remove(i);
                }
            }
            if pot != frame.pot_end {
                return Err(LEDGER);
            }
        }
        let &[first, last] = live.as_slice() else {
            return Err("Choose a river that began with two players.");
        };
        let ((us, ours), (them, theirs)) = if first.0.seat == action.seat {
            (first, last)
        } else if last.0.seat == action.seat {
            (last, first)
        } else {
            return Err(LEDGER);
        };
        if river.pot_start != pot
            || ours <= 0
            || theirs <= 0
            || us.stack - ours != them.stack - theirs
        {
            return Err(LEDGER);
        }

        // Count just the river prefix to determine the price. A fold or a
        // short call on this step must give exactly the same quote.
        let mut paid = [0i64; 2];
        for step in prefix {
            let seat = usize::from(step.seat != us.seat);
            if step.seat != [us.seat, them.seat][seat] || step.amount < 0 || step.pot_before != pot
            {
                return Err(LEDGER);
            }
            paid[seat] = paid[seat].checked_add(step.amount).ok_or(LEDGER)?;
            pot = pot.checked_add(step.amount).ok_or(LEDGER)?;
        }
        let behind = ours - paid[0];
        let owed = paid[1] - paid[0];
        let call = owed.min(behind);
        if pot != action.pot_before || call <= 0 || action.to_call != Some(call) || paid[1] > theirs
        {
            return Err(LEDGER);
        }
        if paid[1] < theirs && call < behind {
            return Err("A raise is still possible. Choose a final all-in call or fold.");
        }
        let refund = owed - call;
        let contested = pot
            .checked_sub(refund)
            .and_then(|p| p.checked_add(call))
            .ok_or(LEDGER)?;
        let hole = us.cards.as_ref().ok_or("Dealt cards are required.")?;
        let mut cards = [0; 7];
        for (i, s) in river.board.iter().chain(hole).enumerate() {
            let card = parse_card(s).map_err(|_| "Invalid card.")?;
            if cards[..i].contains(&card) {
                return Err("Repeated card.");
            }
            cards[i] = card;
        }
        let [a, b, c, d, e, f, g] = cards;
        Ok(Self {
            board: [a, b, c, d, e],
            hero: [f, g],
            hero_seat: us.seat,
            first_seat: first.0.seat,
            pot,
            call,
            refund,
            contested,
        })
    }

    pub fn compare(&self, range: &str, rate: &str, cap: &str) -> Result<Quote, &'static str> {
        let hands = self.hands(range)?;
        let fee = fee(self.contested, rate, cap, true)?;
        let [a, b, c, d, e] = self.board;
        let rank = |[x, y]: [Card; 2]| evaluate(&[a, b, c, d, e, x, y]);
        let ours = rank(self.hero);
        let mut counts = [0; 3];
        let mut weights = [0i64; 3];
        for (cards, w) in hands {
            let i = match ours.cmp(&rank(cards)) {
                Ordering::Greater => 0,
                Ordering::Equal => 1,
                Ordering::Less => 2,
            };
            counts[i] += 1;
            weights[i] += w;
        }
        let total = weights.iter().sum::<i64>();
        if total == 0 {
            return Err("No positive hands remain after removing your cards and the board.");
        }
        let [wins, ties, _] = weights;
        let price = |pot: i64| {
            let split = pot / 2
                + if self.hero_seat == self.first_seat {
                    pot % 2
                } else {
                    0
                };
            // At most 1,326 weights of one million each. All products fit i128.
            let net = i128::from(pot) * i128::from(wins) + i128::from(split) * i128::from(ties)
                - i128::from(self.call) * i128::from(total);
            Price {
                pot,
                split,
                ev_cents: net as f64 / total as f64,
            }
        };
        Ok(Quote {
            counts,
            percent: weights.map(|w| 100. * w as f64 / total as f64),
            fee,
            free: price(self.contested),
            capped: price(self.contested - fee),
        })
    }

    // Preserve the normal last-token-wins convention without rounding weights to f32.
    fn hands(&self, text: &str) -> Result<BTreeMap<[Card; 2], i64>, &'static str> {
        if text.len() > RANGE_LIMIT {
            return Err("Shorten the range to 4,096 bytes.");
        }
        let mut hands = BTreeMap::new();
        let dead = [self.board.as_slice(), &self.hero].concat();
        for token in text.split(',') {
            let (name, w) = match token.split_once(':') {
                Some((name, w)) => (
                    name.trim(),
                    weight(w.trim())
                        .ok_or("Use weights from 0 to 1 with up to six decimal places.")?,
                ),
                None => (token.trim(), 1_000_000),
            };
            if name.is_empty() {
                return Err("Enter the hands that reached this bet, separated by commas.");
            }
            for combo in parse_range(name, &dead)
                .map_err(|_| "Check the range. Use hands like KK, ATs or TcTd:0.34.")?
            {
                hands.insert(combo.cards, w);
            }
        }
        hands.retain(|_, w| *w > 0);
        Ok(hands)
    }
}

fn weight(s: &str) -> Option<i64> {
    let (whole, fraction) = s.split_once('.').unwrap_or((s, "0"));
    if !matches!(whole, "0" | "1")
        || fraction.is_empty()
        || fraction.len() > 6
        || !fraction.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let w = whole.parse::<i64>().ok()? * 1_000_000
        + fraction.parse::<i64>().ok()? * 10i64.pow(6 - fraction.len() as u32);
    (w <= 1_000_000).then_some(w)
}

fn fee(pot: i64, rate: &str, cap: &str, flop_dealt: bool) -> Result<i64, &'static str> {
    let decimal = |s: &str| {
        (s.len() <= 12)
            .then(|| cents(&format!("${}", s.trim())).ok())
            .flatten()
    };
    let bp = decimal(rate)
        .filter(|p| *p <= 10_000)
        .ok_or("Enter a rate from 0 to 100% with at most two decimal places.")?;
    let cap = decimal(cap).ok_or("Enter a USD cap in dollars and cents, like 1.00.")?;
    if !flop_dealt {
        return Ok(0);
    }
    let raw = pot.checked_mul(bp).ok_or(LEDGER)?;
    let (base, rem) = (raw / 10_000, raw % 10_000);
    let up = rem > 5_000 || (rem == 5_000 && base % 2 == 1);
    Ok((base + i64::from(up)).min(cap))
}

pub(crate) struct Price {
    pub pot: i64,
    pub split: i64,
    pub ev_cents: f64,
}
pub(crate) struct Quote {
    pub counts: [usize; 3],
    pub percent: [f64; 3],
    pub fee: i64,
    pub free: Price,
    pub capped: Price,
}
