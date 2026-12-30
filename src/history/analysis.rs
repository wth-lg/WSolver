//! One reconciled snapshot plus explicit street-start ranges. The model
//! never receives the rest of the history or the opponent's shown cards.
pub(crate) mod later;

use super::{
    Outcome, Record, Street,
    review::{Decision, Observed, Position, Prefix},
};
use chop_solver::solve::NodeReport;
use chop_solver::{
    cards::{parse_board, parse_card},
    range::parse_range,
    tree::Kind,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wsolver::{Solution, Stop};

const MAX_SECONDS: u32 = 15;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub hand_index: usize,
    pub decision_index: usize,
    pub assumptions: Assumptions,
}

#[derive(Clone, Deserialize, Serialize)]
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
    pub fn starter([oop_range, ip_range]: [String; 2]) -> Self {
        Self {
            oop_range,
            ip_range,
            target_exploitability: None,
            max_iterations: None,
            threads: None,
        }
    }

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

impl From<&Solution> for Convergence {
    fn from(solution: &Solution) -> Self {
        Self {
            stopped: solution.stopped,
            iterations: solution.iterations,
            exploitability_pct: solution.exploitability_pct,
        }
    }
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
    validate_hand(&d.prefix(), oop, ip)?;
    if let Some(reason) = wager_issue(d) {
        return Err(reason.message().into());
    }
    Ok(())
}

pub(crate) enum WagerIssue {
    OverStack,
    Precision,
    Raises,
}

impl WagerIssue {
    fn message(self) -> &'static str {
        match self {
            Self::OverStack => {
                "recorded wager exceeds the effective stack and cannot match the solver"
            }
            Self::Precision => {
                "solver precision would change a recorded amount by at least half a cent"
            }
            Self::Raises => "analysis supports at most two raises per street",
        }
    }
}

// A covering shove counts as a raise only after an opening bet.
fn raise_count(d: &Decision) -> usize {
    let mut steps = d.line.iter().chain([&d.observed]);
    let raises = steps.clone().filter(|s| s.kind == Kind::Raise).count();
    let shove = steps.clone().any(|s| s.kind == Kind::AllIn);
    raises + usize::from(shove && steps.any(|s| s.kind == Kind::Bet))
}

pub(crate) fn wager_issue(d: &Decision) -> Option<WagerIssue> {
    if d.line
        .iter()
        .chain([&d.observed])
        .any(|s| s.to_bb > d.stack_start_bb)
    {
        Some(WagerIssue::OverStack)
    } else if !d.fits_solver_precision() {
        Some(WagerIssue::Precision)
    } else if raise_count(d) > 2 {
        Some(WagerIssue::Raises)
    } else {
        None
    }
}

fn menu<'a>(steps: impl Iterator<Item = &'a Observed>) -> Value {
    let mut bets = Vec::new();
    let mut raises = Vec::new();
    let mut all_in = false;
    for step in steps {
        match step.kind {
            Kind::Bet => bets.push(step.to_bb),
            Kind::Raise => raises.push(step.to_bb),
            Kind::AllIn => all_in = true,
            _ => {}
        }
    }
    json!({
        "bet": [50], "bet_chips": bets, "raise": [50], "raise_chips": raises, "allin": all_in
    })
}

fn validate_hand(d: &Prefix, oop: &str, ip: &str) -> Result<(), String> {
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

fn model(
    d: &Prefix,
    assumptions: &Assumptions,
    sizes: Value,
    raise_cap: usize,
) -> Result<Value, String> {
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
    let later = json!({"bet": [50], "allin": false});
    let mut spot = json!({
        "board": d.board.join(" "), "pot": d.pot_start_bb, "stack": d.stack_start_bb,
        "oop_range": assumptions.oop_range, "ip_range": assumptions.ip_range,
        "lines": d.study_lines().ok_or("unsupported prior action")?,
        "raise_cap": raise_cap, "allin_threshold": 1.0,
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
    }] = sizes;
    Ok(spot)
}

pub(super) fn grade_model(d: &Decision, assumptions: &Assumptions) -> Result<Value, String> {
    model(
        &d.prefix(),
        assumptions,
        menu(d.line.iter().chain([&d.observed])),
        raise_count(d).clamp(1, 2),
    )
}

pub(super) fn assess(d: &Decision, solution: &Solution, target: f64) -> (Convergence, Grade) {
    let convergence = Convergence::from(solution);
    let grade = compare(d, solution, target).unwrap_or_else(|reason| Grade::NoGrade {
        reason: reason.into(),
    });
    (convergence, grade)
}

/// Solve only the selected street and its possible continuations. The caller
/// supplies both ranges before any action on the street.
pub fn grade(d: &Decision, assumptions: &Assumptions) -> Result<Analysis, String> {
    let spot = grade_model(d, assumptions)?;
    let solved = if let Some(reason) = wager_issue(d) {
        Err(reason.message().into())
    } else {
        wsolver::solve(serde_json::from_value(spot.clone()).map_err(|e| e.to_string())?)
    };
    let (convergence, grade) = match solved {
        Err(reason) => (None, Grade::NoGrade { reason }),
        Ok(solution) => {
            let (progress, grade) =
                assess(d, &solution, assumptions.limits().target_exploitability);
            (Some(progress), grade)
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
    let (hero_reach, actions) = action_values(node, &d.hero_cards)?;
    let best = actions
        .iter()
        .map(|a| a.ev_bb)
        .fold(f32::NEG_INFINITY, f32::max);
    Ok(Grade::Graded {
        hero_reach,
        ev_loss_bb: best - actions[observed_index].ev_bb,
        observed_index,
        actions,
    })
}

fn action_values(
    node: &NodeReport,
    cards: &[String; 2],
) -> Result<(f32, Vec<ActionValue>), &'static str> {
    let [a, b] = cards;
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
    Ok((hero.reach, actions))
}

pub struct PracticeReport {
    pub actions: Vec<ActionValue>,
    pub convergence: Convergence,
}

/// Train a new Native profile from the street start. Only prior wagers can
/// add exact sizes to the half-pot defaults. No answer enters this function.
pub fn rehearse(d: &Prefix, assumptions: &Assumptions) -> Result<PracticeReport, String> {
    if !d.check_prices() {
        return Err("A price before this decision loses precision in the model.".into());
    }
    if d.line.iter().any(|a| a.to_bb > d.stack_start_bb) {
        return Err("An earlier wager exceeds the effective stack.".into());
    }
    let spot = model(d, assumptions, menu(d.line.iter()), 2)?;
    let solution = wsolver::solve(serde_json::from_value(spot).map_err(|e| e.to_string())?)?;
    if solution.stopped != Stop::Target
        || solution.exploitability_pct > assumptions.limits().target_exploitability
    {
        return Err("Target missed. Try narrower street-start ranges.".into());
    }
    let node = d
        .decision_node(&solution.nodes)
        .ok_or("The model could not reproduce the exact prior action sizes and seats.")?;
    let (_, actions) = action_values(node, &d.hero_cards)?;
    Ok(PracticeReport {
        actions,
        convergence: Convergence::from(&solution),
    })
}
