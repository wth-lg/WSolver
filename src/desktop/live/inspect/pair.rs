//! Two physical river prices on one frozen betting line. Only the deal changes.
use super::{Load, Revision, Step};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use wsolver::{
    navigation::CompactSession,
    postflop::inspect::{RiverLimits, RiverPrices},
};

pub(super) enum Comparison {
    Choose,
    Read(u8, Load<[RiverPrices; 2]>),
}

pub(super) fn read(
    live: &CompactSession,
    revision: &Revision,
    mut line: Vec<Step>,
    player: usize,
    hand: [u8; 2],
    second: u8,
    cancel: &AtomicBool,
) -> Result<[RiverPrices; 2], &'static str> {
    let start = Instant::now();
    let mut deals = line.iter().enumerate().filter_map(|(i, s)| match s {
        Step::Deal(c) => Some((i, *c)),
        _ => None,
    });
    let (Some((index, first)), None) = (deals.next(), deals.next()) else {
        return Err("Start on the turn and deal one river.");
    };
    if first == second || hand.contains(&second) {
        return Err("Choose a different river outside this hand.");
    }

    // Retain the normal per-card byte, work and time caps within one shared deadline.
    let remaining = || {
        if cancel.load(Ordering::Relaxed) {
            return Err("Comparison cancelled.");
        }
        Duration::from_secs(2)
            .checked_sub(start.elapsed())
            .filter(|t| !t.is_zero())
            .ok_or("The two-second comparison limit was reached.")
    };
    let price = |path: &[Step]| {
        let mut limits = RiverLimits::default();
        limits.limits.max_time = limits.limits.max_time.min(remaining()?);
        live.price_river(revision, path, player, hand, limits, cancel)
    };
    let a = price(&line)?;
    line[index] = Step::Deal(second);
    let b = price(&line)?;
    remaining()?;
    validate(&a, &b)?;
    Ok([a, b])
}

fn validate(a: &RiverPrices, b: &RiverPrices) -> Result<(), &'static str> {
    if a.player != b.player || a.hand.cards != b.hand.cards {
        return Err("The acting player or hand changed.");
    }
    if a.actions.is_empty()
        || a.paid_total != b.paid_total
        || a.paid_on_river != b.paid_on_river
        || a.actions.len() != b.actions.len()
        || a.actions.iter().zip(&b.actions).any(|(x, y)| {
            x.action.kind != y.action.kind
                || x.action.amount != y.action.amount
                || x.payment != y.payment
        })
    {
        return Err("The legal moves or their prices differ.");
    }
    for row in [a, b] {
        if row.hand.compatible_reach == 0. || row.actions.iter().any(|a| a.values.is_none()) {
            return Err(
                "On at least one river, no opponent hand can reach this line against your cards.",
            );
        }
        if row.hand.joint_probability == 0. {
            return Err("This hand is off path on at least one river.");
        }
        if row.hand.uniform_fallback {
            return Err("One river uses an untrained equal mix for this hand.");
        }
    }
    Ok(())
}
