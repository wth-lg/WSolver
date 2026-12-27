//! Independent flop solves for one decision. Board probabilities use the
//! original ranges. The summary conditions on coverage and reaching the line.

use super::Flop;
use crate::{
    Spot, Stop,
    navigation::{Action, Decision, MAX_DECISIONS, Tree},
};
use chop_solver::cards::{Card, card_name, parse_board};
use std::{sync::atomic::AtomicBool, time::Instant};

pub const MAX_BOARDS: usize = 32;

#[derive(Debug)]
pub struct Strategy {
    /// Acting player's chips from the start of the street.
    pub ev: f64,
    /// In the exact column order of [Report::actions].
    pub frequencies: Vec<f64>,
}

#[derive(Debug)]
pub enum Status {
    Complete(Strategy),
    /// No private deal allows this flop.
    Blocked,
    /// The target was met but no legal deal reaches the decision.
    Unreached,
    /// A live hand uses an action without a finite native value.
    MissingEv,
    /// See the row's stop reason and measured gap.
    MissedTarget,
    /// The report ran out of time before starting this solve.
    Expired,
    Cancelled,
    Failed(String),
}

#[derive(Debug)]
pub struct Measurement {
    pub stopped: Stop,
    pub iterations: u32,
    /// Best-response gap as a percentage of the starting pot.
    pub gap_pct: f64,
}

#[derive(Debug)]
pub struct Row {
    pub flop: Flop,
    pub status: Status,
    pub measurement: Option<Measurement>,
    /// P(line | flop), provisional on a missed target. None if not measured.
    pub line_probability: Option<f64>,
}

#[derive(Debug)]
pub struct Report {
    pub rows: Vec<Row>,
    pub line: Vec<String>,
    /// 0 for OOP, 1 for IP.
    pub player: usize,
    /// Exact navigation key and native action (chip amount is the street total).
    pub actions: Vec<(String, Action)>,
    /// P(selected flop), including unfinished boards.
    pub selected_mass: f64,
    /// P(flop with a complete, reached strategy), before weighting by the line.
    pub covered_mass: f64,
    /// Joint probability of a covered flop and the requested action line.
    pub reached_mass: f64,
    /// Conditional on that joint event. None when it has no mass.
    pub mean: Option<Strategy>,
}

#[derive(Clone, Copy, Debug)]
pub struct Progress {
    pub completed: usize,
    pub total: usize,
    pub cards: [Card; 3],
}

fn validate(spot: &Spot, line: &[&str], seconds: f64) -> Result<(), String> {
    if !spot.after.is_empty() || !spot.locks.is_empty() {
        return Err("Start at the flop without an after line or locks.".into());
    }
    spot.validate()?;
    if !(seconds > 0. && seconds <= 3600.) || spot.max_seconds.is_some_and(|s| s > 3600.) {
        return Err("Report and solve limits must be positive and at most 3600 seconds.".into());
    }
    if line.len() > MAX_DECISIONS || spot.lines.iter().any(|l| l.len() > MAX_DECISIONS) {
        return Err("Decision line too long.".into());
    }
    let bytes = [&spot.board, &spot.oop_range, &spot.ip_range]
        .into_iter()
        .chain(spot.lines.iter().flatten())
        .map(String::len)
        .chain(line.iter().map(|s| s.len()))
        .fold(0, usize::saturating_add);
    if bytes > crate::MAX_INPUT_BYTES {
        return Err("Flop study text exceeds 1 MiB.".into());
    }
    if parse_board(&spot.board)?.len() != 3 {
        return Err("Expected a three-card flop template.".into());
    }
    Ok(())
}

/// Compare 1–32 distinct physical flops in caller order. The template must
/// itself be a valid native flop spot. Only its board and time limit change.
/// Supply exact starting-street keys, or an empty line for the root.
///
/// Run off the UI thread. One solve at a time uses all template workers and
/// the original memory guard. Return false before a board to cancel the rest.
/// The report clock includes catalog preparation. An active solve can overrun
/// by preflight, one iteration and final measurements. Per-board time defaults
/// to 60 seconds and is capped at the remaining report budget.
pub fn compare(
    template: &Spot,
    boards: &[[Card; 3]],
    line: &[&str],
    max_seconds: f64,
    mut proceed: impl FnMut(Progress) -> bool,
) -> Result<Report, String> {
    let start = Instant::now();
    let remaining = || max_seconds - start.elapsed().as_secs_f64();
    if !(1..=MAX_BOARDS).contains(&boards.len()) {
        return Err(format!("Choose 1 to {MAX_BOARDS} physical flops."));
    }
    let mut selected = Vec::with_capacity(boards.len());
    for mut cards in boards.iter().copied() {
        cards.sort_unstable();
        let [a, b, c] = cards;
        if c >= 52 || a == b || b == c || selected.contains(&cards) {
            return Err(format!("Invalid or duplicate flop: {cards:?}"));
        }
        selected.push(cards);
    }
    validate(template, line, max_seconds)?;
    let tree = Tree::new(template.clone())?;
    let decision = tree.decision(line)?;
    let catalog = super::calculate(
        [&template.oop_range, &template.ip_range],
        template.threads,
        &AtomicBool::new(false),
    )?
    .ok_or("Flop count cancelled.")?;

    let mut rows = Vec::with_capacity(boards.len());
    let mut cancelled = false;
    for cards in selected {
        let flop = catalog
            .boards
            .iter()
            .find(|f| f.cards == cards)
            .ok_or("Unknown flop.")?;
        if !cancelled && remaining() > 0. {
            cancelled = !proceed(Progress {
                completed: rows.len(),
                total: boards.len(),
                cards,
            });
        }
        let mut row = Row {
            flop: flop.clone(),
            status: Status::Expired,
            measurement: None,
            line_probability: None,
        };
        if flop.mass == 0. {
            row.status = Status::Blocked;
        } else if cancelled {
            row.status = Status::Cancelled;
        } else if remaining() > 0. {
            row.status =
                evaluate(template, decision, &mut row, remaining).unwrap_or_else(Status::Failed);
        }
        rows.push(row);
    }
    Ok(summarize(rows, decision))
}

fn evaluate(
    template: &Spot,
    decision: &Decision,
    row: &mut Row,
    remaining: impl Fn() -> f64,
) -> Result<Status, String> {
    let mut spot = template.clone();
    spot.board = row.flop.cards.map(card_name).concat();
    let limit = spot.max_seconds.unwrap_or(60.).min(remaining());
    if limit <= 0. {
        return Ok(Status::Expired);
    }
    spot.max_seconds = Some(limit);
    let tree =
        Tree::new(spot).map_err(|e| format!("Native tree rejected a positive-mass flop: {e}"))?;
    let node = tree.decision(&decision.line)?;
    fn column(c: &crate::navigation::Choice) -> (&str, Action) {
        (&c.key, c.action)
    }
    if node.player != decision.player
        || !node
            .choices
            .iter()
            .map(column)
            .eq(decision.choices.iter().map(column))
    {
        return Err("Incompatible player or action columns.".into());
    }
    let index = node.index;
    if remaining() <= 0. {
        return Ok(Status::Expired);
    }
    let solved = tree.solve()?;
    let result = solved.solution();
    row.measurement = Some(Measurement {
        stopped: result.stopped,
        iterations: result.iterations,
        gap_pct: result.exploitability_pct,
    });
    let dist = solved.distribution(index)?;
    let p = dist.as_ref().map_or(0., |d| d.probability);
    if !(0.0..=1.).contains(&p) || (dist.is_some() && p * row.flop.probability == 0.) {
        return Err("Line probability outside numerical range.".into());
    }
    row.line_probability = Some(p);
    if result.stopped != Stop::Target
        || result.exploitability_pct > f64::from(template.target_exploitability)
    {
        return Ok(Status::MissedTarget);
    }
    let Some(dist) = dist else {
        return Ok(Status::Unreached);
    };
    let mut ev = 0.;
    for (hand, combo) in dist.hands[decision.player]
        .iter()
        .zip(&result.nodes[index].combos)
    {
        if hand.probability == 0. {
            continue;
        }
        for (&freq, &value) in combo.strategy.iter().zip(&combo.ev) {
            if freq == 0. {
                continue;
            }
            let Some(value) = value.filter(|x| x.is_finite()) else {
                return Ok(Status::MissingEv);
            };
            ev += hand.probability * f64::from(freq) * f64::from(value);
        }
    }
    if !ev.is_finite() || dist.actions.iter().any(|a| !a.probability.is_finite()) {
        return Err("Non-finite decision value or strategy.".into());
    }
    Ok(Status::Complete(Strategy {
        ev,
        frequencies: dist.actions.iter().map(|a| a.probability).collect(),
    }))
}

fn summarize(rows: Vec<Row>, decision: &Decision) -> Report {
    let mut covered_mass = 0.;
    let mut reached_mass = 0.;
    let eligible = rows.iter().filter_map(|row| match &row.status {
        Status::Complete(values) => Some((row.flop.probability, row.line_probability?, values)),
        _ => None,
    });
    for (chance, reach, _) in eligible.clone() {
        covered_mass += chance;
        reached_mass += chance * reach;
    }
    let mean = (reached_mass > 0.).then(|| {
        let mut mean = Strategy {
            ev: 0.,
            frequencies: vec![0.; decision.choices.len()],
        };
        for (chance, reach, values) in eligible {
            let weight = chance * reach / reached_mass;
            mean.ev += weight * values.ev;
            for (sum, freq) in mean.frequencies.iter_mut().zip(&values.frequencies) {
                *sum += weight * freq;
            }
        }
        mean
    });
    Report {
        line: decision.line.clone(),
        player: decision.player,
        actions: decision
            .choices
            .iter()
            .map(|c| (c.key.clone(), c.action))
            .collect(),
        selected_mass: rows.iter().map(|r| r.flop.probability).sum(),
        rows,
        covered_mass,
        reached_mass,
        mean,
    }
}

#[test]
fn response_weights_include_both_blockers_and_the_shove() {
    let mut spot: Spot = crate::from_json(include_bytes!("../../../examples/flop.json")).unwrap();
    spot.oop_range = "AsAd,KhKc:0.5".into();
    spot.ip_range = "AsAh,TsTd:0.5".into();
    let boards = ["2c3d4h", "2c9sTh", "2c3cAs", "2cKhAs"]
        .map(|s| parse_board(s).unwrap().try_into().unwrap());
    let r = compare(&spot, &boards, &["allin"], 60., |_| true).unwrap();
    assert!(matches!(r.rows[3].status, Status::Blocked));
    assert!((r.selected_mass - 2.2 / 17296.).abs() < 1e-15);
    assert_eq!(r.covered_mass, r.selected_mass);
    let mut sum = 0.;
    let mut reach = 0.;
    for (row, mass) in r.rows.iter().zip([1., 1., 0.2]) {
        let Status::Complete(values) = &row.status else {
            panic!("{row:?}")
        };
        let w = mass * row.line_probability.unwrap();
        sum += w * values.frequencies[1];
        reach += w;
    }
    assert!((r.mean.unwrap().frequencies[1] - sum / reach).abs() < 1e-12);
}
