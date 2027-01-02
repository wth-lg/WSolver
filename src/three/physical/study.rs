//! Portable three-player postflop study. All amounts use 0.01 bb ticks.
use super::{Cards, Estimate, Layout, Options, Selection, check};
use crate::{
    postflop::update::METHODS,
    table::{
        MAX_NODES,
        streets::{Level, Size, Sizes, Start, Street},
    },
};
use serde::{Deserialize, Serialize};
use std::{sync::atomic::AtomicBool, time::Duration};

pub const EXAMPLE: &str = include_str!("../../../examples/three-study.json");

/// One-based seats, clockwise. Stacks are chips behind at entry.
/// Big blind amounts are decimal strings, not floating-point chips.
/// Separate sizes with commas, raise levels with a slash, and player
/// overrides with a bar. For example, `50%, 75% | 2=33% / 2.5x, all-in`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub board: String,
    pub pot_bb: String,
    pub stacks_bb: [String; 3],
    pub button: usize,
    pub min_bet_bb: String,
    pub ranges: [String; 3],
    /// Conditional action shares, separate from the starting ranges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locks: Vec<super::lock::Rule>,
    #[serde(default)]
    pub flop: String,
    #[serde(default)]
    pub turn: String,
    #[serde(default)]
    pub river: String,
    pub method: String,
    pub rounds: u32,
    pub check_every: u32,
    pub target_pct: f64,
    pub workers: usize,
    pub memory_mib: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<u64>,
}

/// A bounded public layout. Check the quote before scheduling the solve.
pub struct Plan {
    pub layout: Layout,
    pub options: Options,
    pub estimate: Estimate,
}

/// An adaptive plan quotes the representation selected for this budget.
pub struct AutoPlan {
    pub layout: Layout,
    pub options: Options,
    pub selection: Selection,
}

fn hundredths(s: &str) -> Option<u32> {
    let (whole, fraction) = match s.trim().split_once('.') {
        Some((n, d)) if (1..=2).contains(&d.len()) => (n, d),
        Some(_) => return None,
        None => (s.trim(), ""),
    };
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let cents = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u32>().ok()? * 10,
        _ => fraction.parse().ok()?,
    };
    whole
        .parse::<u32>()
        .ok()?
        .checked_mul(100)?
        .checked_add(cents)
}

fn amount(s: &str, field: &str) -> Result<u32, String> {
    hundredths(s)
        .ok_or_else(|| format!("enter {field} in bb with up to two decimal places, like 12.50"))
}

fn size(value: &str) -> Result<Size, String> {
    let v = value.trim().to_ascii_lowercase();
    let small = |n: &str| hundredths(n).and_then(|n| u16::try_from(n).ok());
    if v == "all-in" || v == "jam" {
        return Ok(Size::AllIn);
    }
    if let Some(n) = v.strip_suffix('%') {
        return small(n)
            .map(Size::Pot)
            .ok_or_else(|| "use a pot percentage up to 655.35%, like 50%".into());
    }
    if let Some(n) = v.strip_suffix('x') {
        return small(n)
            .map(Size::Times)
            .ok_or_else(|| "use a raise multiple up to 655.35x, like 2.5x".into());
    }
    hundredths(v.strip_suffix("bb").unwrap_or(&v))
        .map(Size::To)
        .ok_or_else(|| format!("unknown size {value:?}. Try 50%, 3bb, 2.5x on raises, or all-in"))
}

fn list(s: &str) -> Result<Vec<Size>, String> {
    if s.trim() == "-" {
        return Ok(Vec::new());
    }
    s.split(',').map(size).collect()
}

fn seat(value: usize) -> Result<usize, String> {
    if !(1..=3).contains(&value) {
        return Err("choose seat 1, 2 or 3".into());
    }
    Ok(value - 1)
}

fn level(s: &str) -> Result<Level, String> {
    let mut pieces = s.split('|');
    let common = list(pieces.next().unwrap())?;
    let mut overrides = Vec::new();
    for entry in pieces {
        let (n, values) = entry
            .split_once('=')
            .ok_or("use a seat override like 2=50%, all-in")?;
        let player = seat(n.trim().parse().map_err(|_| "choose seat 1, 2 or 3")?)?;
        overrides.push((player, list(values)?));
    }
    Ok(Level { common, overrides })
}

fn street(s: &str, name: &str, past: bool) -> Result<Vec<Level>, String> {
    if s.trim().is_empty() {
        return Ok(vec![]);
    }
    if past {
        return Err(format!(
            "clear the {name} sizes. That street has already been dealt."
        ));
    }
    if s.len() > 4096 {
        return Err(format!("use at most 4096 bytes of {name} sizes"));
    }
    s.split('/')
        .enumerate()
        .map(|(i, v)| level(v).map_err(|e| format!("{name} level {}: {e}", i + 1)))
        .collect()
}

impl Study {
    /// Quote a study using the original deal table.
    pub fn prepare(&self, cancel: &AtomicBool) -> Result<Plan, String> {
        let (layout, options) = self.setup(cancel)?;
        let estimate = layout.estimate(options)?;
        check(cancel)?;
        Ok(Plan {
            layout,
            options,
            estimate,
        })
    }

    /// Choose and quote an evaluator using the same rules as [Layout::solve_auto].
    pub fn prepare_auto(&self, cancel: &AtomicBool) -> Result<AutoPlan, String> {
        let (layout, options) = self.setup(cancel)?;
        let selection = layout.select(options)?;
        check(cancel)?;
        Ok(AutoPlan {
            layout,
            options,
            selection,
        })
    }

    fn setup(&self, cancel: &AtomicBool) -> Result<(Layout, Options), String> {
        check(cancel)?;
        let method = METHODS
            .iter()
            .find(|m| m.2 == self.method)
            .ok_or_else(|| {
                format!(
                    "choose a method from {}",
                    METHODS.iter().map(|m| m.2).collect::<Vec<_>>().join(", ")
                )
            })?
            .0;
        let options = Options {
            method,
            rounds: self.rounds,
            check_every: self.check_every,
            target_pct: self.target_pct,
            workers: self.workers,
            memory_mib: self.memory_mib,
            time_limit: self.time_ms.map(Duration::from_millis),
        };
        if !(1..=crate::MAX_SOLVE_MIB).contains(&options.memory_mib) {
            return Err("use 1–8192 MiB of solver memory".into());
        }
        let cards = Cards::new(
            &self.board,
            self.ranges.each_ref().map(String::as_str),
            cancel,
        )?;
        let n = cards.start().len();
        let start = Start {
            street: match n {
                3 => Street::Flop,
                4 => Street::Turn,
                _ => Street::River,
            },
            button: seat(self.button).map_err(|e| format!("button: {e}"))?,
            stacks: self
                .stacks_bb
                .iter()
                .enumerate()
                .map(|(i, s)| amount(s, &format!("stack {}", i + 1)))
                .collect::<Result<_, _>>()?,
            min_bet: amount(&self.min_bet_bb, "the minimum bet")?,
            pot: amount(&self.pot_bb, "the pot")?,
        };
        let sizes = Sizes {
            flop: street(&self.flop, "flop", n > 3)?,
            turn: street(&self.turn, "turn", n > 4)?,
            river: street(&self.river, "river", false)?,
        };
        let layout = cards.layout(start, &sizes, MAX_NODES, cancel)?.with_locks(
            &self.locks,
            self.memory_mib << 20,
            cancel,
        )?;
        Ok((layout, options))
    }
}
