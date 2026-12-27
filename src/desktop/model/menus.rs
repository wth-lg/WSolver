//! Street indices are absolute. Changing from turn to flop must not shift the turn menu.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wsolver::navigation::{Kind, Tree};

pub const STREETS: [&str; 3] = ["Flop", "Turn", "River"];
// A fourth row would overlap the feedback in the compact Practice view.
pub const MAX_ACTIONS: usize = 3;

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
                spec[key] = seat.native(self.cap).map_err(|e| format!("{name} — {e}"))?;
                // A future street has no fixed pot yet, but a shove can never be raised.
                let other = &pair[1 - player];
                let can_reraise = self.cap == 2
                    && !seat.bets.trim().is_empty()
                    && !other.raises.trim().is_empty();
                if i > first
                    && !seat.raises.trim().is_empty()
                    && other.bets.trim().is_empty()
                    && !can_reraise
                {
                    return Err(format!(
                        "{name} — No bet to raise. Add a bet for the other seat or clear this raise."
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
                    "{name} — Bets merge or are too small. Change the sizes or the all-in threshold."
                ));
            }
            if !seat.raises.trim().is_empty()
                && !tree.decisions().iter().any(|d| {
                    d.player == i && d.choices.len() > 2 && d.choices[1].action.kind == Kind::Call
                })
            {
                return Err(format!(
                    "{name} — No bet to raise. Clear the raise or give the other seat a smaller bet."
                ));
            }
        }
        Ok(())
    }
}

impl Sizes {
    fn native(&self, cap: u32) -> Result<Value, String> {
        let bets = values(
            &self.bets,
            1.,
            "Use bets of at least 1% of pot, like 33, 75.",
        )?;
        let raises = values(
            &self.raises,
            2.,
            "Use raise multiples of at least 2, like 2.5 or 3.",
        )?;
        if cap == 0 && !raises.is_empty() {
            return Err("Increase the raise cap or clear the raises.".into());
        }
        let extra = usize::from(self.allin);
        if bets.len() + 1 + extra > MAX_ACTIONS || raises.len() + 2 + extra > MAX_ACTIONS {
            return Err(format!(
                "Only {MAX_ACTIONS} actions fit. Remove a size or turn off All-in. Check or Fold and Call count too."
            ));
        }
        Ok(json!({"bet":bets, "raise_x":raises, "allin":self.allin}))
    }
}

fn values(text: &str, min: f32, hint: &str) -> Result<Vec<f32>, String> {
    if text.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut sizes = Vec::new();
    for part in text.split(',') {
        if sizes.len() == MAX_ACTIONS - 1 {
            return Err(format!(
                "Use fewer sizes. Each decision supports up to {MAX_ACTIONS} actions."
            ));
        }
        let part = part.trim();
        let value = part.parse::<f32>().map_err(|_| hint)?;
        if !value.is_finite() || value < min {
            return Err(hint.into());
        }
        // Accept plain decimals only when the engine can round-trip the input.
        let mut digits = part.trim_start_matches('0');
        if digits.contains('.') {
            digits = digits.trim_end_matches('0').trim_end_matches('.');
        }
        if digits != value.to_string() {
            return Err("Use a plain decimal with fewer digits to avoid rounding.".into());
        }
        if sizes.contains(&value) {
            return Err("Remove repeated sizes.".into());
        }
        sizes.push(value);
    }
    sizes.sort_by(f32::total_cmp);
    Ok(sizes)
}
