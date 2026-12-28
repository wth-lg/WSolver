//! Street indices are absolute. Changing from turn to flop must not shift the turn menu.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wsolver::navigation::{Kind, Tree};

pub const STREETS: [&str; 3] = ["Flop", "Turn", "River"];
pub const MAX_ACTIONS: usize = 5;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Menus {
    pub streets: [Option<[Sizes; 2]>; 3],
    pub cap: u32,
    pub threshold: u8,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sizes {
    pub bets: String,
    pub raises: String,
    pub allin: bool,
}

impl Menus {
    pub fn new(first: usize, bets: &str) -> Self {
        let mut menus = Self {
            streets: [None, None, None],
            cap: 1,
            threshold: 95,
        };
        menus.set_start(first);
        for seat in menus.streets[first].iter_mut().flatten() {
            seat.bets = bets.into();
        }
        menus
    }

    pub fn set_start(&mut self, first: usize) {
        for (i, street) in self.streets.iter_mut().enumerate() {
            if i < first {
                *street = None;
            } else {
                street.get_or_insert_with(|| {
                    std::array::from_fn(|_| Sizes {
                        bets: "50".into(),
                        raises: String::new(),
                        allin: false,
                    })
                });
            }
        }
    }

    pub fn bytes(&self) -> usize {
        self.streets
            .iter()
            .flatten()
            .flatten()
            .map(|s| s.bets.len() + s.raises.len())
            .sum()
    }

    pub fn configure(&self, spec: &mut Value, first: usize) -> Result<(), String> {
        self.write_rules(spec, first, false)
    }

    // A stored recipe has no board or stack. Check even its first street for
    // impossible raises, then check prices against the actual spot on use.
    pub fn plan_rules(&self) -> Result<Value, String> {
        let first = self
            .streets
            .iter()
            .position(Option::is_some)
            .ok_or("Missing betting rules.")?;
        let mut spec = json!({});
        self.write_rules(&mut spec, first, true)?;
        Ok(spec)
    }

    fn write_rules(&self, spec: &mut Value, first: usize, plan: bool) -> Result<(), String> {
        if self.cap > 2 || !matches!(self.threshold, 95 | 100) {
            return Err("Choose a raise cap of 0, 1 or 2 and a threshold of 95% or 100%.".into());
        }
        spec["raise_cap"] = self.cap.into();
        spec["allin_threshold"] = json!(self.threshold as f32 / 100.);
        for (i, street) in self.streets.iter().enumerate() {
            if street.is_some() != (i >= first) {
                return Err("Reopen Advanced sizes and check the streets for this board.".into());
            }
            let Some(pair) = street else { continue };
            for (player, seat) in pair.iter().enumerate() {
                let name = format!("{} · {}", STREETS[i], ["OOP", "IP"][player]);
                let key = STREETS[i].to_lowercase() + ["", "_ip"][player];
                spec[key] = seat
                    .native(self.cap, i == 2)
                    .map_err(|e| format!("{name} — {e}"))?;
                // A future street has no fixed pot yet, but a shove can never be raised.
                let other = &pair[1 - player];
                let can_open = |s: &Sizes| {
                    let bets = s.bets.trim();
                    !bets.is_empty() && !(i == 2 && bets == "geo")
                };
                let can_reraise =
                    self.cap == 2 && can_open(seat) && !other.raises.trim().is_empty();
                if (plan || i > first)
                    && !seat.raises.trim().is_empty()
                    && !can_open(other)
                    && !can_reraise
                {
                    return Err(format!(
                        "{name} — No bet to raise. Add a non-all-in bet for the other seat or clear this raise."
                    ));
                }
            }
        }
        Ok(())
    }

    // Pot or stack edits can merge bets or remove every opportunity to raise.
    pub fn check_tree(&self, tree: &Tree, first: usize) -> Result<(), String> {
        let opening = [&tree.decisions()[0], tree.decision(&["check"])?];
        for (i, seat) in self.streets[first].iter().flatten().enumerate() {
            let name = format!("{} · {}", STREETS[first], ["OOP", "IP"][i]);
            let bets = seat.bets.trim().split_terminator(',').count() + usize::from(seat.allin);
            if opening[i].choices.len() != 1 + bets {
                return Err(format!(
                    "{name} — Bets merge or are too small. Spread them apart or remove a size that becomes all-in."
                ));
            }
            if seat.raises.trim().is_empty() {
                continue;
            }
            let max_raises = tree
                .decisions()
                .iter()
                .filter(|d| d.player == i && d.choices[0].action.kind == Kind::Fold)
                .map(|d| d.choices.len() - 2)
                .max()
                .unwrap_or(0);
            if max_raises == 0 {
                return Err(format!(
                    "{name} — No legal raise. Increase by at least the last bet or raise. You can’t raise a shove."
                ));
            }
            // A mixed menu can shrink against larger bets. Require its choices
            // to be distinct somewhere, without invalidating old multiple-only saves.
            if seat.raises.contains(['%', 'b', 'x'])
                && max_raises < seat.raises.split(',').count() + usize::from(seat.allin)
            {
                return Err(format!(
                    "{name} — No line offers all these raises. Check the minimum raise, matching amounts and the all-in threshold."
                ));
            }
        }
        Ok(())
    }
}

impl Sizes {
    fn native(&self, cap: u32, river: bool) -> Result<Value, String> {
        let bets = List::parse(&self.bets, Field::Bet)?;
        let raises = List::parse(&self.raises, Field::Raise)?;
        if river && self.allin && bets.geo {
            return Err("On the river, geo and All-in both shove. Keep just one.".into());
        }
        if cap == 0 && raises.len() != 0 {
            return Err("Increase the raise cap or clear the raises.".into());
        }
        let extra = usize::from(self.allin);
        if bets.len() + 1 + extra > MAX_ACTIONS || raises.len() + 2 + extra > MAX_ACTIONS {
            return Err(format!(
                "Only {MAX_ACTIONS} actions fit. Remove a size or turn off All-in. Check or Fold and Call count too."
            ));
        }
        Ok(json!({
            "bet": bets.percent, "bet_chips": bets.chips, "bet_geometric": bets.geo,
            "raise": raises.percent, "raise_chips": raises.chips, "raise_x": raises.multiples,
            "allin": self.allin
        }))
    }
}

enum Field {
    Bet,
    Raise,
}

#[derive(Default)]
struct List {
    percent: Vec<f32>,
    chips: Vec<f32>,
    multiples: Vec<f32>,
    geo: bool,
}

impl List {
    fn len(&self) -> usize {
        self.percent.len() + self.chips.len() + self.multiples.len() + usize::from(self.geo)
    }

    fn parse(text: &str, field: Field) -> Result<Self, String> {
        let mut list = Self::default();
        if text.trim().is_empty() {
            return Ok(list);
        }
        let hint = match field {
            Field::Bet => "Use comma-separated bets like 50%, 9bb, geo.",
            Field::Raise => "Use comma-separated raises like 2.5x, 40%, 27bb.",
        };
        for part in text.split(',').map(str::trim) {
            if list.len() == MAX_ACTIONS - 1 {
                return Err(format!(
                    "Use fewer sizes. Each decision supports up to {MAX_ACTIONS} actions."
                ));
            }
            let (sizes, value) = if let Some(n) = part.strip_suffix("bb") {
                let v = decimal(n, hint)?;
                if v <= 0.001 || v > 10_000_000. {
                    return Err(
                        "Fixed amounts must exceed 0.001 bb and be at most 10,000,000 bb.".into(),
                    );
                }
                (&mut list.chips, v)
            } else if part == "geo" && matches!(field, Field::Bet) {
                if list.geo {
                    return Err("Use geo only once per bet list.".into());
                }
                list.geo = true;
                continue;
            } else if part.ends_with('%') || matches!(field, Field::Bet) {
                let v = decimal(part.strip_suffix('%').unwrap_or(part), hint)?;
                if v < 1. {
                    return Err("Use at least 1% of pot.".into());
                }
                (&mut list.percent, v)
            } else {
                let v = decimal(part.strip_suffix('x').unwrap_or(part), hint)?;
                if v < 2. {
                    return Err("Use raise multiples of at least 2, like 2.5x.".into());
                }
                (&mut list.multiples, v)
            };
            if sizes.contains(&value) {
                return Err("Remove repeated sizes.".into());
            }
            sizes.push(value);
        }
        for sizes in [&mut list.percent, &mut list.chips, &mut list.multiples] {
            sizes.sort_by(f32::total_cmp);
        }
        Ok(list)
    }
}

fn decimal(part: &str, hint: &str) -> Result<f32, String> {
    let value = part.parse::<f32>().map_err(|_| hint)?;
    if !value.is_finite() || value <= 0. {
        return Err(hint.into());
    }
    // Compare plain decimals without insignificant zeros, including 0.5bb.
    let mut digits = part.trim_start_matches('0');
    if digits.contains('.') {
        digits = digits.trim_end_matches('0').trim_end_matches('.');
    }
    if digits != value.to_string().trim_start_matches('0') {
        return Err("Use a plain decimal with fewer digits to avoid rounding.".into());
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::model::Setup;

    #[test]
    fn a_percent_raise_prices_the_pot_after_calling() {
        let mut menus = Menus::new(2, "9bb");
        let pair = menus.streets[2].as_mut().unwrap();
        pair[0].bets = "33%, 0.5bb".into();
        pair[0].raises = "2.5x, 40%, 30bb".into();
        let setup = Setup {
            pot: "27".into(),
            menus: Some(Box::new(menus)),
            ..Setup::default()
        };
        let tree = setup.tree().unwrap();
        let spot = tree.spot();
        assert_eq!(spot.river.bet, [33.]);
        assert_eq!(spot.river.bet_chips, [0.5]);
        let reply = tree.decision(&["check", "bet:9"]).unwrap();
        for key in ["raise:22.5", "raise:27", "raise:30"] {
            assert!(reply.choice(key).is_ok());
        }
    }

    #[test]
    fn reject_ambiguous_and_unrepresentable_amounts() {
        for bets in [
            "50,50%",
            "geo,geo",
            "2x",
            "0.001bb",
            "7.50000001bb",
            "50,,9bb",
        ] {
            assert!(List::parse(bets, Field::Bet).is_err(), "{bets}");
        }
        for raises in ["geo", "1.5x", "0.5%", "2,2x"] {
            assert!(List::parse(raises, Field::Raise).is_err(), "{raises}");
        }
    }
}
