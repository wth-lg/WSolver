//! One reconciled snapshot plus explicit street-start ranges. The model
//! never receives the rest of the history or the opponent's shown cards.
use super::{
    Outcome, Record, Street,
    review::{Decision, Position},
};
use chop_solver::{
    cards::{parse_board, parse_card},
    range::parse_range,
    tree::Kind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Instant;
use wsolver::{Solution, Stop};

const MAX_SECONDS: u32 = 15;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub hand_index: usize,
    pub decision_index: usize,
    pub assumptions: Assumptions,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assumptions {
    pub oop_range: String,
    pub ip_range: String,
    /// Gap as a percentage of the starting pot.
    pub target_exploitability: Option<f64>,
    pub max_iterations: Option<u32>,
    pub threads: Option<usize>,
}

#[derive(Serialize)]
pub struct Limits {
    pub target_exploitability: f64,
    pub max_iterations: u32,
    pub threads: usize,
}

impl Assumptions {
    pub fn limits(&self) -> Limits {
        Limits {
            target_exploitability: self.target_exploitability.unwrap_or(0.1),
            max_iterations: self.max_iterations.unwrap_or(2000),
            threads: self.threads.unwrap_or(1),
        }
    }
}

#[derive(Serialize)]
pub struct Analysis {
    pub decision: Decision,
    /// The exact JSON input for `wsolver solve`. Both players use the same menus.
    pub spot: Value,
    pub rake_bb: f64,
    pub convergence: Option<Convergence>,
    #[serde(flatten)]
    pub grade: Grade,
}

#[derive(Serialize)]
pub struct Convergence {
    pub stopped: Stop,
    pub iterations: u32,
    pub exploitability_pct: f64,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Grade {
    Graded {
        hero_reach: f32,
        actions: Vec<ActionValue>,
        observed_index: usize,
        ev_loss_bb: f32,
    },
    NoGrade {
        reason: String,
    },
}

#[derive(Serialize)]
pub struct ActionValue {
    pub kind: Kind,
    pub to_bb: f32,
    pub probability: f32,
    /// Expected payoff from the start of this street.
    pub ev_bb: f32,
}

impl Request {
    pub fn analyze(&self, records: &[Record]) -> Result<Analysis, String> {
        let record = records
            .get(self.hand_index)
            .ok_or_else(|| format!("hand_index is out of range ({} records)", records.len()))?;
        if let Outcome::Error {
            line_number,
            message,
        } = record.outcome
        {
            return Err(format!(
                "cannot replay hand at line {line_number}: {message}"
            ));
        }
        let review = record.review.as_ref().ok_or("hand has no review")?;
        let decision = review.decisions.get(self.decision_index).ok_or_else(|| {
            format!(
                "decision_index is out of range ({} review decisions). Check replay omissions.",
                review.decisions.len()
            )
        })?;
        grade(decision, &self.assumptions)
    }
}

/// Check the decision and both starting ranges without running a solve.
pub(crate) fn check_pair(d: &Decision, oop: &str, ip: &str) -> Result<(), String> {
    validate_hand(d, oop, ip)?;
    if let Some(reason) = recorded_menu(d).2 {
        return Err(reason.into());
    }
    Ok(())
}

fn recorded_menu(d: &Decision) -> (Value, usize, Option<&'static str>) {
    let mut bets = Vec::new();
    let mut raises = Vec::new();
    let mut all_in = false;
    let mut overbet = false;
    for step in d.line.iter().chain([&d.observed]) {
        overbet |= step.to_bb > d.stack_start_bb;
        match step.kind {
            Kind::Bet => bets.push(step.to_bb),
            Kind::Raise => raises.push(step.to_bb),
            Kind::AllIn => all_in = true,
            _ => {}
        }
    }
    let raise_count = raises.len() + usize::from(all_in && !bets.is_empty());
    let current = json!({
        "bet": [50], "bet_chips": bets, "raise": [50], "raise_chips": raises, "allin": all_in
    });
    let issue = if overbet {
        Some("recorded wager exceeds the effective stack and cannot match the solver")
    } else if !d.fits_solver_precision() {
        Some("solver precision would change a recorded amount by at least half a cent")
    } else if raise_count > 2 {
        Some("analysis supports at most two raises per street")
    } else {
        None
    };
    (current, raise_count, issue)
}

fn validate_hand(d: &Decision, oop: &str, ip: &str) -> Result<(), String> {
    let board = parse_board(&d.board.join(" "))?;
    let oop = parse_range(oop, &board).map_err(|e| format!("oop_range: {e}"))?;
    let ip = parse_range(ip, &board).map_err(|e| format!("ip_range: {e}"))?;
    let (ours, theirs, field) = match d.hero {
        Position::Oop => (oop, ip, "oop_range"),
        Position::Ip => (ip, oop, "ip_range"),
    };
    let [a, b] = &d.hero_cards;
    let (first, second) = (parse_card(a)?, parse_card(b)?);
    let hero = ours
        .iter()
        .find(|c| c.weight > 0. && (c.cards == [first, second] || c.cards == [second, first]))
        .ok_or_else(|| format!("include {a}{b} with positive weight in {field}"))?;
    if !theirs
        .iter()
        .any(|c| !hero.overlaps(c) && hero.weight * c.weight > 0.)
    {
        return Err(format!(
            "opponent range has no legal deal against {a}{b} on this board"
        ));
    }
    Ok(())
}

/// Solve only the selected street and its possible continuations. The caller
/// supplies both ranges before any action on the street.
pub fn grade(d: &Decision, assumptions: &Assumptions) -> Result<Analysis, String> {
    grade_until(d, assumptions, None)
}

pub(super) fn grade_until(
    d: &Decision,
    assumptions: &Assumptions,
    deadline: Option<Instant>,
) -> Result<Analysis, String> {
    validate_hand(d, &assumptions.oop_range, &assumptions.ip_range)?;
    let Limits {
        target_exploitability: target,
        max_iterations: iterations,
        threads,
    } = assumptions.limits();
    if !target.is_finite() || target <= 0. {
        return Err("target_exploitability must be positive (percent of pot)".into());
    }
    if !(1..=20_000).contains(&iterations) || !(1..=64).contains(&threads) {
        return Err("use 1 to 20000 iterations and 1 to 64 threads".into());
    }
    let (current, raise_count, issue) = recorded_menu(d);
    let later = json!({"bet": [50], "allin": false});
    let mut spot = json!({
        "board": d.board.join(" "), "pot": d.pot_start_bb, "stack": d.stack_start_bb,
        "oop_range": assumptions.oop_range, "ip_range": assumptions.ip_range,
        "lines": d.study_lines().ok_or("unsupported prior action")?,
        "raise_cap": raise_count.clamp(1, 2), "allin_threshold": 1.0,
        "threads": threads, "target_exploitability": target, "max_iterations": iterations,
        "max_seconds": MAX_SECONDS, "max_memory_mb": 1024, "river": later
    });
    if d.street == Street::Flop {
        spot["turn"] = later;
    }
    spot[match d.street {
        Street::Flop => "flop",
        Street::Turn => "turn",
        Street::River => "river",
        Street::Preflop => return Err("select a postflop decision".into()),
    }] = current;
    let mut convergence = None;
    let solved = if let Some(reason) = issue {
        Err(reason.into())
    } else {
        if let Some(end) = deadline {
            let remaining = end.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err("session budget exhausted".into());
            }
            spot["max_seconds"] = json!(remaining.as_secs_f64().min(f64::from(MAX_SECONDS)));
        }
        wsolver::solve(serde_json::from_value(spot.clone()).map_err(|e| e.to_string())?)
    };
    let grade = match solved {
        Err(reason) => Grade::NoGrade { reason },
        Ok(solution) => {
            let result = compare(d, &solution, target);
            convergence = Some(Convergence {
                stopped: solution.stopped,
                iterations: solution.iterations,
                exploitability_pct: solution.exploitability_pct,
            });
            result.unwrap_or_else(|reason| Grade::NoGrade {
                reason: reason.into(),
            })
        }
    };
    Ok(Analysis {
        decision: d.clone(),
        spot,
        rake_bb: 0.,
        convergence,
        grade,
    })
}

fn compare(d: &Decision, solution: &Solution, target: f64) -> Result<Grade, &'static str> {
    if solution.stopped != Stop::Target || solution.exploitability_pct > target {
        return Err("accuracy target missed. Increase the iteration budget or narrow the model.");
    }
    let observed_index = d
        .matched_action(&solution.nodes)
        .ok_or("recorded line or action is absent from the exact solver menus")?;
    let node = solution.nodes.last().ok_or("missing decision node")?;
    let [a, b] = &d.hero_cards;
    let (ab, ba) = (format!("{a}{b}"), format!("{b}{a}"));
    let hero = node
        .combos
        .iter()
        .find(|c| c.cards == ab || c.cards == ba)
        .ok_or("hero combo absent at the selected node")?;
    if !(hero.reach > 0. && node.opponent_reach > 0.) {
        return Err("the assigned ranges and strategy do not reach this decision");
    }
    let mut actions = Vec::new();
    for (i, action) in node.actions.iter().enumerate() {
        let probability = *hero
            .strategy
            .get(i)
            .filter(|p| p.is_finite())
            .ok_or("missing action probability")?;
        let ev_bb = hero
            .ev
            .get(i)
            .copied()
            .flatten()
            .filter(|ev| ev.is_finite())
            .ok_or("no compatible opponent reaches this decision with measurable weight")?;
        actions.push(ActionValue {
            kind: action.kind,
            to_bb: action.amount,
            probability,
            ev_bb,
        });
    }
    let best = actions
        .iter()
        .map(|a| a.ev_bb)
        .fold(f32::NEG_INFINITY, f32::max);
    Ok(Grade::Graded {
        hero_reach: hero.reach,
        ev_loss_bb: best - actions[observed_index].ev_bb,
        observed_index,
        actions,
    })
}
