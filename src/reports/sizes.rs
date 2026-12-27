//! Compare a finite list of opening menus with independent compact solves.
//! All values are chips from the start of the spot, even for IP, whose
//! opening decision comes after a check. Both players adapt in each game.

use crate::{
    Spot, Stop,
    navigation::{Action, MAX_DECISIONS, Tree},
    postflop::{Progress, Street, Trainer, sharing::Mode, update::Schedule},
};
use chop_solver::{cards::parse_board, cells::Storage};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

pub const MAX_SIZES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Oop = 0,
    Ip = 1,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub schedule: Schedule,
    pub sharing: Mode,
    /// Total wall time including preparation and callbacks.
    pub max_seconds: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            schedule: Schedule::Stock,
            sharing: Mode::Physical,
            max_seconds: 60.,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Measurement {
    pub stopped: Stop,
    /// Includes iterations, EVs, best responses, gains and gap in percent of pot.
    pub progress: Progress,
    pub physical_nodes: usize,
    pub storage: Mode,
    /// Regret and average arrays in the actual storage mode.
    pub payload_bytes: usize,
    /// Logical trainer estimate. See [Trainer::estimated_bytes] for exclusions.
    pub estimated_bytes: usize,
    /// Approximate game value interval for the selected seat. In exact
    /// arithmetic the lower end is pot minus the opponent's best response
    /// and the upper end is our best response. See [Report::tolerance].
    pub lower: f64,
    pub upper: f64,
}

#[derive(Clone, Debug)]
pub enum Issue {
    Cancelled,
    Budget,
    /// Menu, setup or trainer error, including timeout before any measurement.
    Failed(String),
}

#[derive(Debug)]
pub struct Row {
    /// None for the unchanged reference, otherwise the requested pot percentage.
    pub percent: Option<f32>,
    /// Original budgets, including the per-solve clock. Requests skipped before
    /// navigation have no verified report lines. Use measured rows for handoff.
    pub spot: Spot,
    /// Native check and opening choices, including any shove. Empty if unavailable.
    pub choices: Vec<Action>,
    /// Earlier row with the same legal game. Its result is reused, even on failure.
    pub same_as: Option<usize>,
    pub result: Result<Measurement, Issue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Some game failed, stopped early or missed its target.
    Incomplete,
    /// All requests produce the reference game.
    Equivalent,
    /// No distinct game clears every other interval by the numerical margin.
    Overlap,
    /// Index of the first row for the separated game, possibly the reference.
    Separated(usize),
}

#[derive(Debug)]
pub struct Report {
    pub seat: Seat,
    pub options: Options,
    /// Reference first, then one row per request in caller order.
    pub rows: Vec<Row>,
    pub seconds: f64,
    /// One part in 100,000 of the maximum final pot, in chips. This applies
    /// the trainer's consistency scale to the largest possible payoff range.
    /// This margin is a heuristic for f32 arithmetic. No formal bound is certified.
    pub tolerance: f64,
    pub verdict: Verdict,
}

fn validate(spot: &Spot, sizes: &[f32], seconds: f64) -> Result<Street, String> {
    if !(1..=MAX_SIZES).contains(&sizes.len()) || sizes.iter().any(|p| !p.is_finite() || *p < 1.) {
        return Err(format!(
            "Choose 1 to {MAX_SIZES} finite opening percentages of at least 1%."
        ));
    }
    if !spot.after.is_empty()
        || !spot.locks.is_empty()
        || spot.root_values
        || spot.storage != Storage::F32
    {
        return Err("Use a street start with f32 storage, no locks and root_values off.".into());
    }
    spot.validate()?;
    if !(seconds > 0. && seconds <= 3600.) || spot.max_seconds.is_some_and(|t| t > 3600.) {
        return Err("Report and solve budgets must be positive and at most 3600 seconds.".into());
    }
    if spot.lines.iter().any(|line| line.len() > MAX_DECISIONS)
        || [&spot.board, &spot.oop_range, &spot.ip_range]
            .into_iter()
            .chain(spot.lines.iter().flatten())
            .map(String::len)
            .fold(0, usize::saturating_add)
            > crate::MAX_INPUT_BYTES
    {
        return Err("Spot text or report lines too long.".into());
    }
    Street::of(parse_board(&spot.board)?.len()).ok_or("Expected a flop, turn or river.".into())
}

fn openings(tree: &Tree, seat: Seat) -> Result<Vec<Action>, String> {
    let node = match seat {
        Seat::Oop => &tree.decisions()[0],
        Seat::Ip => tree.decision(&["check"])?,
    };
    Ok(node.choices.iter().map(|c| c.action).collect())
}

fn replace(spot: &mut Spot, street: Street, seat: Seat, percent: f32) -> Result<(), String> {
    let (oop, ip) = match street {
        Street::Flop => (spot.flop.as_mut(), &mut spot.flop_ip),
        Street::Turn => (spot.turn.as_mut(), &mut spot.turn_ip),
        Street::River => (Some(&mut spot.river), &mut spot.river_ip),
    };
    let oop = oop.ok_or("Missing starting menu.")?;
    // Freeze the inherited IP menu before mutating either player's openings.
    let ip = ip.get_or_insert_with(|| oop.clone());
    let menu = match seat {
        Seat::Oop => oop,
        Seat::Ip => ip,
    };
    menu.bet = vec![percent];
    menu.bet_chips.clear();
    menu.bet_geometric = false;

    spot.lines.clear();
    Ok(())
}

fn measure(
    spot: Spot,
    seat: Seat,
    options: Options,
    cancel: &AtomicBool,
    notify: impl FnMut(Progress),
) -> Result<Measurement, String> {
    let pot = f64::from(spot.pot);
    let trainer = match options.sharing {
        Mode::Physical => Trainer::new(spot, cancel),
        Mode::Suits => Trainer::with_suit_sharing(spot, cancel),
    }?;
    let storage = trainer.storage_mode();
    let payload_bytes = trainer.payload_bytes();
    let outcome = trainer.run(options.schedule, cancel, notify)?;
    let progress = outcome.progress;
    let i = seat as usize;
    let lower = pot - progress.best_response_ev[1 - i];
    let upper = progress.best_response_ev[i];
    // Two best-response residuals plus payout balance, each checked by Trainer.
    if !lower.is_finite() || !upper.is_finite() || lower - upper > 3e-5 * pot {
        return Err("Inconsistent best-response interval.".into());
    }
    Ok(Measurement {
        stopped: outcome.stopped,
        progress,
        physical_nodes: outcome.layout.estimate().physical_nodes,
        storage,
        payload_bytes,
        estimated_bytes: outcome.estimated_bytes,
        // Enclose both endpoints if numerical noise reversed a near tie.
        lower: lower.min(upper),
        upper: upper.max(lower),
    })
}

fn verdict(rows: &[Row], tolerance: f64) -> Verdict {
    let mut games = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let Ok(m) = &row.result else {
            return Verdict::Incomplete;
        };
        if m.stopped != Stop::Target {
            return Verdict::Incomplete;
        }
        if row.same_as.is_none() {
            games.push((i, m));
        }
    }
    if games.len() == 1 {
        return Verdict::Equivalent;
    }
    for &(i, m) in &games {
        if games
            .iter()
            .all(|&(j, other)| i == j || m.lower > other.upper + tolerance)
        {
            return Verdict::Separated(i);
        }
    }
    Verdict::Overlap
}

/// Run on a worker. Only the selected seat's first-street percentage, chip
/// and geometric openings are replaced. The all-in flag also controls raises,
/// so it stays in force. The native threshold can turn a request into a shove.
/// Each validated candidate keeps all original report lines that still exist.
///
/// One trainer at a time, with the same schedule, horizon, workers, memory
/// and target. Each solve gets its own clock (default 60 seconds) capped at
/// the remaining report time. Limits are cooperative and can overrun during
/// preparation or a traversal. The callback gets the row index and each
/// complete measurement. Reused rows do no work and emit no measurements.
pub fn compare(
    template: &Spot,
    seat: Seat,
    percentages: &[f32],
    options: Options,
    cancel: &AtomicBool,
    mut notify: impl FnMut(usize, Progress),
) -> Result<Report, String> {
    let start = Instant::now();
    let remaining = || options.max_seconds - start.elapsed().as_secs_f64();
    let street = validate(template, percentages, options.max_seconds)?;
    let reference = openings(&Tree::new(template.clone())?, seat)?;
    let mut rows: Vec<Row> = Vec::with_capacity(percentages.len() + 1);
    for percent in std::iter::once(None).chain(percentages.iter().copied().map(Some)) {
        let mut spot = template.clone();
        if let Some(p) = percent {
            replace(&mut spot, street, seat, p)?;
        }
        let mut choices = Vec::new();
        let mut same_as = None;
        let result = (|| {
            if cancel.load(Ordering::Relaxed) {
                return Err(Issue::Cancelled);
            }
            if remaining() <= 0. {
                return Err(Issue::Budget);
            }
            choices = match percent {
                None => reference.clone(),
                Some(_) => {
                    let tree = Tree::new(spot.clone()).map_err(Issue::Failed)?;
                    spot.lines.extend(
                        template
                            .lines
                            .iter()
                            .filter(|line| tree.decision(line).is_ok())
                            .cloned(),
                    );
                    openings(&tree, seat).map_err(Issue::Failed)?
                }
            };
            if percent.is_some() && choices.len() == 1 {
                return Err(Issue::Failed("No legal opening for this size.".into()));
            }
            // All other menus and raise rules are fixed. Identical native
            // openings therefore lead to identical continuation games.
            same_as = rows.iter().position(|r| {
                r.choices.len() == choices.len() && choices.iter().all(|a| r.choices.contains(a))
            });
            if let Some(i) = same_as {
                return rows[i].result.clone();
            }
            let mut run = spot.clone();
            let seconds = remaining().min(run.max_seconds.unwrap_or(60.));
            if seconds <= 0. {
                return Err(Issue::Budget);
            }
            run.max_seconds = Some(seconds);
            let outcome = measure(run, seat, options, cancel, |p| notify(rows.len(), p));
            if cancel.load(Ordering::Relaxed) {
                return Err(Issue::Cancelled);
            }
            outcome.map_err(Issue::Failed)
        })();
        rows.push(Row {
            percent,
            spot,
            choices,
            same_as,
            result,
        });
    }
    let tolerance = 1e-5 * (f64::from(template.pot) + 2. * f64::from(template.stack));
    Ok(Report {
        seat,
        options,
        seconds: start.elapsed().as_secs_f64(),
        verdict: verdict(&rows, tolerance),
        tolerance,
        rows,
    })
}

#[test]
fn changing_oop_keeps_the_inherited_ip_menu() -> Result<(), String> {
    let spot = crate::from_json(crate::DEMO.as_bytes())?;
    let report = compare(
        &spot,
        Seat::Oop,
        &[50., 100.],
        Options::default(),
        &AtomicBool::new(false),
        |_, _| {},
    )?;
    let half = &report.rows[1];
    assert_eq!(half.spot.river_ip.as_ref().unwrap().bet, [100.]);
    assert_eq!(half.choices[1].amount, 5.);
    assert_eq!(half.spot.lines, [Vec::<String>::new()]);
    assert_eq!(report.rows[2].same_as, Some(0));
    assert_eq!(report.verdict, Verdict::Separated(0));
    Ok(())
}
