//! Bounded local DCFR jobs. Each job owns its input and its Rayon workers.
//!
//! ```
//! let spot: wsolver::Spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
//! let result = wsolver::solve(spot)?;
//! assert_eq!(result.stopped, wsolver::Stop::Target);
//! assert!(result.exploitability_pct <= 0.01);
//! let queens = &result.nodes[1].combos[0];
//! assert!((queens.strategy[1] - 0.5).abs() < 0.02);
//! # Ok::<(), String>(())
//! ```
use chop_solver::{cards::parse_board, range::parse_range, spot::Menu};
use rayon::{ThreadPool, ThreadPoolBuilder};
use serde::de::DeserializeOwned;
use std::time::Instant;

pub use chop_solver::{
    preflop::{PreflopSolution, PreflopSpot},
    solve::{Estimate, Solution, Stop},
    spot::Spot,
    three::{ThreeSpot, solve::ThreeSolution},
};

pub mod equity;
pub mod icm;
pub mod navigation;
pub mod play;
pub mod postflop;
pub mod pot_limit;
pub mod reports;
pub mod river;
pub mod table;
pub mod three;

pub const DEMO: &str = include_str!("../examples/river.json");
pub const MAX_INPUT_BYTES: usize = 1 << 20;
/// Maximum selectable budget for standard local solves on this platform.
/// This is a ceiling on the planned arrays. No memory is reserved up front.
pub const MAX_SOLVE_MIB: usize = if usize::BITS >= 64 { 8192 } else { 2048 };

/// Decode one native spot. Reject typos even in optional fields like resource limits.
pub fn from_json<T: DeserializeOwned>(input: &[u8]) -> Result<T, String> {
    if input.len() > MAX_INPUT_BYTES {
        return Err("spot exceeds 1 MiB".into());
    }
    let mut decoder = serde_json::Deserializer::from_slice(input);
    let mut unknown = None;
    let spot = serde_ignored::deserialize(&mut decoder, |path| {
        unknown.get_or_insert_with(|| path.to_string());
    })
    .map_err(|e| e.to_string())?;
    decoder.end().map_err(|e| e.to_string())?;
    if let Some(field) = unknown {
        return Err(format!("unknown field {field}"));
    }
    Ok(spot)
}

fn pool(threads: usize, seconds: &mut Option<f64>) -> Result<ThreadPool, String> {
    if !(1..=64).contains(&threads) {
        return Err("threads must be between 1 and 64".into());
    }
    let limit = *seconds.get_or_insert(60.0);
    if !(limit > 0.0 && limit <= 3600.0) {
        return Err("max_seconds must be positive and at most 3600".into());
    }
    ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())
}

fn check_memory(mb: usize) -> Result<(), String> {
    if !(1..=MAX_SOLVE_MIB).contains(&mb) {
        return Err(format!(
            "max_memory_mb must be between 1 and {MAX_SOLVE_MIB}"
        ));
    }
    Ok(())
}

fn check_steps<'a>(steps: impl Iterator<Item = &'a String>) -> Result<(), String> {
    for step in steps {
        if let Some((_, amount)) = step.trim().split_once(':')
            && !amount
                .parse::<f32>()
                .is_ok_and(|x| x.is_finite() && x > 0.0)
        {
            return Err(format!("expected a positive action amount in {step:?}"));
        }
    }
    Ok(())
}

fn check_metric(pct: f64) -> Result<(), String> {
    if !pct.is_finite() {
        return Err("could not measure exploitability, check range weights and pot size".into());
    }
    if pct < 0. {
        return Err("Cannot resolve a nonnegative gap at solver precision. Try a looser target or check for tiny weights and nearly blocked ranges.".into());
    }
    Ok(())
}

// Opening sizes before stack clipping. All-in is offered separately.
fn bet_sizes(m: &Menu) -> usize {
    m.bet.len().max(m.donk.as_ref().map_or(0, Vec::len))
        + m.bet_chips.len()
        + usize::from(m.bet_geometric)
}

// With no outstanding bet and no way to open on any remaining street,
// raises are unreachable. IP inherits the base menu unless overridden.
fn forced_runout(spot: &Spot) -> bool {
    spot.locks.is_empty()
        && spot
            .after
            .iter()
            .all(|s| s.trim().eq_ignore_ascii_case("check"))
        && [
            spot.flop.as_ref(),
            spot.flop_ip.as_ref(),
            spot.turn.as_ref(),
            spot.turn_ip.as_ref(),
            Some(&spot.river),
            spot.river_ip.as_ref(),
        ]
        .into_iter()
        .flatten()
        .all(|m| !m.allin && bet_sizes(m) == 0)
}

// The native estimator enumerates even trees that exceed the allocation cap.
// Bound its work before expanding runouts, ignoring pruning by stack and suits.
fn street_paths(oop: &Menu, ip: Option<&Menu>, cap: u32, facing: bool) -> usize {
    let ip = ip.unwrap_or(oop);
    let raises = |m: &Menu| m.raise.len() + m.raise_chips.len() + m.raise_x.len();
    let r = raises(oop).max(raises(ip));
    let responses = (0..cap).fold(1, |n, _| 1 + r * n);
    1 + (bet_sizes(oop) + bet_sizes(ip)).max(usize::from(facing)) * responses
}

fn size(spot: &Spot) -> Result<Estimate, String> {
    check_memory(spot.max_memory_mb)?;
    spot.validate()?;
    check_steps(spot.lines.iter().flatten())?;
    for lock in &spot.locks {
        check_steps(lock.line.iter().chain(lock.strategy.keys()))?;
    }
    let board = parse_board(&spot.board)?;
    let oop = parse_range(&spot.oop_range, &board)?;
    let ip = parse_range(&spot.ip_range, &board)?;
    if !oop.iter().any(|a| {
        ip.iter()
            .any(|b| !a.overlaps(b) && a.weight * b.weight > 0.0)
    }) {
        return Err("no pair of hands can be dealt together on this board".into());
    }
    let mut paths = 1usize;
    for (street, menu, ip, runouts) in [
        (3, spot.flop.as_ref(), spot.flop_ip.as_ref(), 49),
        (4, spot.turn.as_ref(), spot.turn_ip.as_ref(), 48),
        (5, Some(&spot.river), spot.river_ip.as_ref(), 1),
    ] {
        if let Some(menu) = menu {
            let facing = board.len() == street && !spot.after.is_empty();
            let choices = street_paths(menu, ip, spot.raise_cap, facing);
            paths = paths.saturating_mul(runouts * choices);
        }
    }
    if paths > 100_000_000 {
        return Err("too many paths to estimate safely, reduce sizes or raise_cap".into());
    }
    let mut estimate = chop_solver::solve::estimate(spot)?;
    // The native budget check runs at decisions. Include the final terminals too.
    let max_nodes = if board.len() == 3 {
        50_000_000
    } else {
        500_000
    };
    estimate.fits &=
        estimate.tree_nodes <= max_nodes && estimate.total_mb <= spot.max_memory_mb as f64;
    Ok(estimate)
}

/// Size a heads-up postflop tree without training or allocating the strategy arrays.
pub fn estimate(mut spot: Spot) -> Result<Estimate, String> {
    pool(spot.threads, &mut spot.max_seconds)?.install(|| size(&spot))
}

/// Solve a heads-up flop, turn or river spot. Return the root by default.
pub fn solve(spot: Spot) -> Result<Solution, String> {
    solve_with_estimate(spot).map(|(_, solution)| solution)
}

/// Return the preflight tree estimate alongside the trained strategy.
pub fn solve_with_estimate(mut spot: Spot) -> Result<(Estimate, Solution), String> {
    pool(spot.threads, &mut spot.max_seconds)?.install(|| {
        let estimate = fitted(&spot)?;
        train(spot).map(|solution| (estimate, solution))
    })
}

/// A validated spot and its private workers. The estimate is for this exact
/// input. The strategy arrays are only allocated when training starts.
pub struct PreparedSolve {
    spot: Spot,
    workers: ThreadPool,
    estimate: Estimate,
}

impl PreparedSolve {
    /// Check limits and size the tree once, before scheduling it alongside other solves.
    pub fn new(mut spot: Spot) -> Result<Self, String> {
        let workers = pool(spot.threads, &mut spot.max_seconds)?;
        let estimate = workers.install(|| fitted(&spot))?;
        Ok(Self {
            spot,
            workers,
            estimate,
        })
    }

    pub fn estimate(&self) -> &Estimate {
        &self.estimate
    }

    /// Return None if the shared deadline has passed before starting the solve.
    /// The spot's own time limit still applies. Setup, one iteration and the
    /// final evaluation can run past either limit.
    pub fn solve_before(self, deadline: Instant) -> Result<Option<Solution>, String> {
        let mut spot = self.spot;
        self.workers.install(move || {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            spot.max_seconds = Some(spot.max_seconds.unwrap_or(60.).min(left.as_secs_f64()));
            train(spot).map(Some)
        })
    }
}

fn fitted(spot: &Spot) -> Result<Estimate, String> {
    let estimate = size(spot)?;
    if !estimate.fits {
        return Err(format!(
            "tree exceeds the {} MiB budget or node limit ({} nodes, {:.3} MiB)",
            spot.max_memory_mb, estimate.tree_nodes, estimate.total_mb
        ));
    }
    Ok(estimate)
}

fn train(mut spot: Spot) -> Result<Solution, String> {
    if spot.lines.is_empty() {
        spot.lines.push(vec![]);
    }
    let mut solution = chop_solver::solve::solve(&spot)?;
    let check_only = if parse_board(&spot.board)?.len() == 5 {
        // Only check, check, showdown has three nodes from a river start.
        // A prior check leaves two. A prior bet can leave three (fold/call).
        matches!((spot.after.len(), solution.tree_nodes), (0, 3) | (1, 2))
    } else {
        forced_runout(&spot)
    };
    if check_only {
        // No alternative action means exactly zero gain. The native f32
        // payoffs can fail to sum to the pot. Reject residuals as large as
        // one Study display unit (0.001% pot), regardless of the target.
        let gap = solution.exploitability_pct;
        if !gap.is_finite() || gap.abs() >= 0.001 {
            return Err("The measured gap is inconsistent with a forced checkdown. Check for tiny weights or nearly blocked ranges.".into());
        }
        solution.exploitability_pct = 0.;
        solution.stopped = Stop::Target;
    } else {
        check_metric(solution.exploitability_pct)?;
    }
    Ok(solution)
}

/// Heads-up open, shove or fold, then call or fold.
pub fn preflop(mut spot: PreflopSpot) -> Result<PreflopSolution, String> {
    let solution = pool(spot.threads, &mut spot.max_seconds)?
        .install(|| chop_solver::preflop::solve_preflop(&spot))?;
    check_metric(solution.exploitability_pct)?;
    Ok(solution)
}

/// Three-player turn or river. The reported percentage is the mean unilateral gain.
pub fn three(mut spot: ThreeSpot) -> Result<ThreeSolution, String> {
    check_memory(*spot.max_memory_mb.get_or_insert(1024))?;
    if spot.lines.is_empty() {
        spot.lines.push(vec![]);
    }
    check_steps(spot.lines.iter().flatten())?;
    let solution = pool(spot.threads, &mut spot.max_seconds)?
        .install(|| chop_solver::three::solve::solve_three(&spot))?;
    check_metric(solution.exploitability_pct)?;
    for gain in solution.gains_pct {
        check_metric(gain)?;
    }
    Ok(solution)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_turn_requires_checks_on_the_river_too() {
        let mut spot: Spot = from_json(
            br#"{
            "board":"6c 8s Kd 2c", "pot":12, "stack":33,
            "oop_range":"8d8c", "ip_range":"AhAd",
            "turn":{"bet":[], "allin":false}, "river":{"bet":[], "allin":false},
            "target_exploitability":0, "max_iterations":1
        }"#,
        )
        .unwrap();
        let forced = solve(spot.clone()).unwrap();
        assert_eq!(forced.exploitability_pct, 0.);
        assert_eq!(forced.stopped, Stop::Target);

        spot.river_ip = Some(Menu {
            bet: vec![50.],
            ..spot.river.clone()
        });
        let strategic = solve(spot).unwrap();
        assert!(strategic.exploitability_pct > 0.);
        assert_eq!(strategic.stopped, Stop::Iterations);
    }

    #[test]
    fn forced_river_checks_and_facing_a_bet_can_both_have_three_nodes() {
        let mut spot: Spot = from_json(
            br#"{
            "board":"Qs 9h 4d 2c 7s", "pot":10, "stack":36,
            "oop_range":"KK,JJ:0.3,QT:0.5", "ip_range":"22,QQ:0.7,JJ,AKs",
            "river":{"bet":[], "allin":false}, "target_exploitability":0, "max_iterations":1
        }"#,
        )
        .unwrap();
        let checked = solve(spot.clone()).unwrap();
        assert_eq!(checked.exploitability_pct, 0.);
        assert_eq!(checked.stopped, Stop::Target);

        spot.after = vec!["check".into()];
        assert_eq!(solve(spot.clone()).unwrap().exploitability_pct, 0.);

        spot.after = vec!["bet:10".into()];
        let facing = solve(spot).unwrap();
        assert_eq!(facing.tree_nodes, checked.tree_nodes);
        assert!(facing.exploitability_pct > 0.);
        assert_eq!(facing.stopped, Stop::Iterations);
    }
}
