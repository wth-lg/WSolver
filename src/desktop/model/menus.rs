//! Street indices are absolute. Changing from turn to flop must not shift the turn menu.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const STREETS: [&str; 3] = ["Flop", "Turn", "River"];
pub const MAX_ACTIONS: usize = 4;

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
                "At most {MAX_ACTIONS} actions, including Check or Fold and Call. Remove a size or turn off All-in."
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
        if part.parse::<f64>().ok() != value.to_string().parse::<f64>().ok() {
            return Err("Use fewer digits so the solver can represent this size.".into());
        }
        if sizes.contains(&value) {
            return Err("Remove repeated sizes.".into());
        }
        sizes.push(value);
    }
    sizes.sort_by(f32::total_cmp);
    Ok(sizes)
}
