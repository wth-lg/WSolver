//! Keep the native row fields and attach legal-deal probabilities in column order.
use super::METHODS;
use chop_solver::solve::ComboReport;
use serde::Serialize;
use std::io::Write;
use wsolver::{
    Spot, Stop, from_json,
    navigation::{Action, Method, OpeningTarget, Solved, Tree},
    postflop::{frequency::Update, sharing::Mode},
};

#[derive(Serialize)]
struct Report<'a> {
    version: &'static str,
    solver: &'static str,
    method: &'static str,
    method_key: &'static str,
    storage: &'static str,
    requested_suit_sharing: bool,
    actual_suit_sharing: bool,
    payload_bytes: usize,
    physical_payload_bytes: usize,
    estimated_bytes: usize,
    pot: f32,
    lock_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    opening_frequency: Option<Opening<'a>>,
    best_response_scope: &'static str,
    ev_chips: [f64; 2],
    best_response_ev_chips: [f64; 2],
    gains_chips: [f64; 2],
    target_exploitability: f32,
    exploitability_pct: f64,
    stopped: Stop,
    iterations: u32,
    seconds: f64,
    tree_nodes: usize,
    nodes: Vec<Node<'a>>,
}

#[derive(Serialize)]
struct Opening<'a> {
    key: &'a str,
    target: f64,
    achieved: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    update: Option<&'static str>,
}

#[derive(Serialize)]
struct Node<'a> {
    line: &'a [String],
    player: usize,
    opponent_reach: f32,
    line_probability: f64,
    actions: Vec<Column<'a>>,
    combos: Vec<Combo<'a>>,
}

#[derive(Serialize)]
struct Column<'a> {
    key: &'a str,
    #[serde(flatten)]
    action: &'a Action,
    probability: Option<f64>,
}

#[derive(Serialize)]
struct Combo<'a> {
    #[serde(flatten)]
    row: &'a ComboReport,
    deal_share: Option<f64>,
}

fn node<'a>(solved: &'a Solved, line: &[String]) -> Result<Node<'a>, String> {
    let decision = solved.tree().decision(line)?;
    let report = &solved.solution().nodes[decision.index];
    let player = report.player;
    let deals = solved.distribution(decision.index)?;
    Ok(Node {
        line: &report.line,
        player,
        opponent_reach: report.opponent_reach,
        line_probability: deals.as_ref().map_or(0., |d| d.probability),
        actions: decision
            .choices
            .iter()
            .map(|c| Column {
                key: &c.key,
                action: &c.action,
                probability: deals.as_ref().map(|d| d.actions[c.column].probability),
            })
            .collect(),
        combos: report
            .combos
            .iter()
            .enumerate()
            .map(|(i, row)| Combo {
                row,
                deal_share: deals.as_ref().map(|d| d.hands[player][i].probability),
            })
            .collect(),
    })
}

pub(super) fn percent(input: &str) -> Result<f64, String> {
    let number = input.strip_suffix('%').unwrap_or(input);
    let (whole, part) = number.split_once('.').unwrap_or((number, ""));
    if !whole.is_empty()
        && part.len() <= 2
        && whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
        && let Ok(p) = number.parse::<f64>()
        && (0.0..=100.).contains(&p)
    {
        return Ok(p / 100.);
    }
    Err("Enter a percent from 0 to 100 with up to two decimal places, such as 50 or 62.5.".into())
}

pub(super) fn check_opening(tree: &Tree, action: &str) -> Result<(), String> {
    if !tree.spot().locks.is_empty() {
        return Err("Remove hand locks before setting an opening frequency.".into());
    }
    let root = tree.decisions().first().ok_or("no opening decision")?;
    if root.choices.len() < 2 {
        return Err("Choose a spot with at least two opening actions.".into());
    }
    root.choice(action).map_err(|err| {
        let keys = root
            .choices
            .iter()
            .map(|c| c.key.as_str())
            .collect::<Vec<_>>();
        format!("{err}. Choose one of {}", keys.join(", "))
    })?;
    Ok(())
}

pub(crate) fn solve(
    path: &str,
    key: &str,
    frequency: Option<OpeningTarget<'_>>,
    out: &mut impl Write,
) -> Result<(), String> {
    let &(method, name, method_key) =
        METHODS.iter().find(|&&(_, _, k)| k == key).ok_or_else(|| {
            format!(
                "unknown Compact method {key:?}. Choose one of {}",
                super::keys()
            )
        })?;
    let spot: Spot = from_json(&crate::read_input(path)?)?;
    let sharing = if spot.isomorphism {
        Mode::Suits
    } else {
        Mode::Physical
    };
    // Navigation checks every requested path, then expands the reports to a full street.
    let mut lines = spot.lines.clone();
    if lines.is_empty() {
        lines.push(vec![]);
    }
    let tree = Tree::new(spot)?;
    let cancel = &false.into();
    let solved = if let Some(f) = frequency {
        check_opening(&tree, f.key)?;
        tree.solve_frequency_with(f, method, sharing, cancel, |_| {})?
    } else {
        tree.solve_compact(method, sharing, cancel, |_| {})?
    };
    let Method::Compact(info) = solved.method() else {
        return Err("expected a Compact report".into());
    };
    let spot = solved.tree().spot();
    let result = solved.solution();
    let report = Report {
        version: env!("CARGO_PKG_VERSION"),
        solver: "Compact",
        method: name,
        method_key,
        storage: "f32",
        requested_suit_sharing: info.requested == Mode::Suits,
        actual_suit_sharing: info.storage == Mode::Suits,
        payload_bytes: info.payload_bytes,
        physical_payload_bytes: info.physical_payload_bytes,
        estimated_bytes: info.estimated_bytes,
        pot: spot.pot,
        lock_count: spot.locks.len(),
        opening_frequency: solved.opening_rate().map(|rule| Opening {
            key: &solved.tree().decisions()[0].choices[rule.column].key,
            target: rule.target,
            achieved: rule.achieved,
            update: (rule.update == Update::Mirror).then_some("mirror"),
        }),
        best_response_scope: if solved.opening_rate().is_some() {
            "opening_frequency"
        } else if spot.locks.is_empty() {
            "unrestricted"
        } else {
            "lock_restricted"
        },
        ev_chips: info.progress.ev,
        best_response_ev_chips: info.progress.best_response_ev,
        gains_chips: info.progress.gain,
        target_exploitability: spot.target_exploitability,
        exploitability_pct: result.exploitability_pct,
        stopped: result.stopped,
        iterations: result.iterations,
        seconds: result.seconds,
        tree_nodes: result.tree_nodes,
        nodes: lines
            .iter()
            .map(|line| node(&solved, line))
            .collect::<Result<_, _>>()?,
    };
    // Finish all fallible lookups first, then stream without a second copy of the rows.
    serde_json::to_writer(out, &report).map_err(|e| e.to_string())
}
