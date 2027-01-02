pub mod menus;
pub(super) mod receive;

use chop_solver::{
    cards::{Card, parse_board, rank, rank_char, suit},
    solve::NodeReport,
    tree::{Action, Kind},
};
use serde_json::json;
use std::{
    sync::{Arc, atomic::AtomicBool},
    thread,
};
use wsolver::{
    Spot, Stop,
    navigation::{CompactSession, Method, Next, Solved, Tree},
    postflop::{
        Progress,
        sharing::Mode,
        update::{Method as TrainingMethod, Predictive, Schedule},
    },
};

pub const LINE_UNAVAILABLE: &str = "This line is unavailable. Choose Solve from start to keep these settings and return to the first decision.";
const LATER_BET_PERCENT: u8 = 50;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Storage {
    F32,
    I16,
}

/// Shared method keys for compact Hold’em and exact Omaha setups.
/// Unmarked Hold’em spots use Native.
#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Compact {
    #[serde(rename = "stock")]
    Stock,
    #[serde(rename = "hs-15")]
    Hs15,
    #[serde(rename = "hs-30")]
    Hs30,
    #[serde(rename = "cfr-plus")]
    CfrPlus,
    #[serde(rename = "dcfr-plus")]
    DcfrPlus,
    #[serde(rename = "dcfr")]
    Dcfr,
    #[serde(rename = "pcfr-plus")]
    PcfrPlus,
    #[serde(rename = "pdcfr-plus")]
    PdcfrPlus,
    #[serde(rename = "half")]
    Half,
}

impl Compact {
    pub fn schedule(self) -> TrainingMethod {
        match self {
            Self::Stock => TrainingMethod::Standard(Schedule::Stock),
            Self::Hs15 => TrainingMethod::Standard(Schedule::Hs15),
            Self::Hs30 => TrainingMethod::Standard(Schedule::Hs30),
            Self::CfrPlus => TrainingMethod::Standard(Schedule::CfrPlus),
            Self::DcfrPlus => TrainingMethod::Standard(Schedule::DcfrPlus),
            Self::Dcfr => TrainingMethod::Standard(Schedule::Dcfr),
            Self::PcfrPlus => TrainingMethod::Predictive(Predictive::PcfrPlus),
            Self::PdcfrPlus => TrainingMethod::Predictive(Predictive::PdcfrPlus),
            Self::Half => TrainingMethod::Predictive(Predictive::Half),
        }
    }
}

pub fn schedule_name(schedule: impl Into<TrainingMethod>) -> &'static str {
    match schedule.into() {
        TrainingMethod::Standard(Schedule::Stock) => "Stock",
        TrainingMethod::Standard(Schedule::CfrPlus) => "CFR+",
        TrainingMethod::Standard(Schedule::DcfrPlus) => "DCFR+",
        TrainingMethod::Standard(Schedule::Dcfr) => "DCFR",
        TrainingMethod::Standard(Schedule::Hs15) => "HS-15",
        TrainingMethod::Standard(Schedule::Hs30) => "HS-30",
        TrainingMethod::Predictive(Predictive::PcfrPlus) => "PCFR+",
        TrainingMethod::Predictive(Predictive::PdcfrPlus) => "PDCFR+",
        TrainingMethod::Predictive(Predictive::Half) => "Half",
    }
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub max_iterations: u32,
    pub max_seconds: u32,
    pub max_memory_mb: u32,
    pub storage: Storage,
    pub isomorphism: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compact: Option<Compact>,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_iterations: 2000,
            max_seconds: 15,
            max_memory_mb: Self::STANDARD_MIB,
            storage: Storage::F32,
            isomorphism: true,
            compact: None,
        }
    }
}

impl Limits {
    pub(super) const STANDARD_MIB: u32 = 1536;
    pub(super) const COMPACT_MIB: u32 = 2048;

    pub(super) const LOCAL_MIB: u32 = wsolver::MAX_SOLVE_MIB as u32;

    pub(super) fn sharing(&self) -> Mode {
        if self.isomorphism {
            Mode::Suits
        } else {
            Mode::Physical
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.compact.is_some() && self.storage != Storage::F32 {
            return Err("The compact solver requires f32. Choose Native to use i16.".into());
        }
        if !(1..=100_000).contains(&self.max_iterations) {
            return Err("Enter 1 to 100,000 iterations as a whole number.".into());
        }
        if !(1..=60).contains(&self.max_seconds) {
            return Err("Enter 1 to 60 whole seconds.".into());
        }
        let ceiling = Self::LOCAL_MIB;
        if !(1..=ceiling).contains(&self.max_memory_mb) {
            let solver = if self.compact.is_some() {
                "Compact"
            } else {
                "Native"
            };
            return Err(format!(
                "{solver} memory must be a whole number from 1 to {ceiling} MiB."
            ));
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub board: String,
    pub pot: String,
    pub stack: String,
    pub oop: String,
    pub ip: String,
    pub bets: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menus: Option<Box<menus::Menus>>,
    pub threads: String,
    pub target: String,
    #[serde(default, skip_serializing_if = "Limits::is_default")]
    pub limits: Limits,
    /// Exact public action keys. Older saves and street starts omit the line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub line: Vec<String>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            board: "Qs 9h 4d 2c 7s".into(),
            pot: "12".into(),
            stack: "36".into(),
            oop: "22+,A2+,K5+,K2s+,Q7+,Q3s+,J8+,J4s+,T8+,T5s+,98,95s+,85s+,75s+,64s+,53s+,43s"
                .into(),
            ip: "44+,A7+,A2s+,K9+,K5s+,Q9+,Q6s+,J9+,J7s+,T8+,97s+,86s+,75s+,65s,54s".into(),
            bets: "50, 100".into(),
            menus: None,
            threads: thread::available_parallelism()
                .map_or(2, |n| n.get().min(8))
                .to_string(),
            target: "0.1".into(),
            limits: Limits::default(),
            line: Vec::new(),
        }
    }
}

pub(super) const COMPACT_MEMORY: &str = "The compact solver needs at least ";

#[derive(Clone, Copy)]
pub(super) enum Ceiling {
    Nodes,
    Memory,
}

pub(super) struct Failure {
    pub message: String,
    pub retry_mib: Option<u32>,
    pub ceiling: Option<Ceiling>,
}

pub(super) fn native_price(mut spot: Spot) -> Result<(wsolver::Estimate, Option<u32>), String> {
    let budget = spot.max_memory_mb;
    // Count once at the local ceiling so a node limit never looks like a memory fix.
    spot.max_memory_mb = Limits::LOCAL_MIB as usize;
    let mut estimate = wsolver::estimate(spot)?;
    let needed = estimate.total_mb.ceil() as u32;
    let raise = (estimate.fits && needed as usize > budget).then_some(needed);
    estimate.fits &= needed as usize <= budget;
    Ok((estimate, raise))
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self {
            message,
            retry_mib: None,
            ceiling: None,
        }
    }
}

fn compact_price(error: &str) -> Option<(&str, usize)> {
    let (kind, bytes) = error
        .strip_suffix(" bytes, above max_memory_mb")?
        .rsplit_once(" needs ")?;
    Some((kind, bytes.parse::<usize>().ok()?.div_ceil(1 << 20)))
}

fn compact_error(error: String, budget: u32) -> String {
    if let Some((_, required)) = compact_price(&error) {
        return format!(
            "{COMPACT_MEMORY}{required} MiB for this spot. Your memory limit is {budget} MiB."
        );
    }
    error
}

// Range parser errors may quote an entire malformed token.
fn range_error(message: String) -> String {
    if message.len() > 160 {
        "Check the range text. Separate hands with commas and use weights from 0 to 1.".into()
    } else {
        message
    }
}

fn number(s: &str, name: &str) -> Result<f32, String> {
    s.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.)
        .ok_or_else(|| format!("Enter a positive number for {name}."))
}

pub(super) struct Inputs {
    pub pot: f32,
    pub stack: f32,
    pub threads: usize,
    pub target: f32,
}

impl Setup {
    pub fn check_size(&self) -> Result<(), String> {
        let bytes: usize = [
            &self.board,
            &self.pot,
            &self.stack,
            &self.oop,
            &self.ip,
            &self.bets,
            &self.threads,
            &self.target,
        ]
        .into_iter()
        .chain(&self.line)
        .map(String::len)
        .sum();
        if bytes + self.menus.as_ref().map_or(0, |m| m.bytes()) > wsolver::MAX_INPUT_BYTES {
            return Err("Study inputs exceed 1 MiB combined. Copy and shorten a large field, then clear it and paste again.".into());
        }
        Ok(())
    }

    pub fn cards(&self) -> Result<Vec<Card>, String> {
        let invalid = "Enter 3, 4 or 5 different cards, like Qs 9h 4d.";
        // A board needs at most ten non-separator bytes. Avoid expanding
        // an invalid paste into a list of cards or a copy in the error label.
        if self.board.len() > wsolver::MAX_INPUT_BYTES
            || self
                .board
                .bytes()
                .filter(|b| !b.is_ascii_whitespace() && *b != b',')
                .nth(10)
                .is_some()
        {
            return Err(
                "The board takes at most 5 cards. Remove extra cards or characters.".into(),
            );
        }
        let cards =
            parse_board(&self.board).map_err(|e| if e.len() > 160 { invalid.into() } else { e })?;
        if !(3..=5).contains(&cards.len()) {
            return Err(invalid.into());
        }
        Ok(cards)
    }

    pub(super) fn inputs(&self) -> Result<Inputs, String> {
        self.limits.validate()?;
        let pot = number(&self.pot, "the pot")?;
        let stack = number(&self.stack, "the effective stack")?;
        let target = self.goal()?;
        let threads = self
            .threads
            .trim()
            .parse::<usize>()
            .map_err(|_| "Enter a thread count from 1 to 64.")?;
        if !(1..=64).contains(&threads) {
            return Err("Choose between 1 and 64 threads.".into());
        }
        Ok(Inputs {
            pot,
            stack,
            threads,
            target,
        })
    }

    fn spot(&self, count: usize) -> Result<Spot, String> {
        let Inputs {
            pot,
            stack,
            threads,
            target,
        } = self.inputs()?;
        let mut spec = json!({
            "board": self.board, "pot": pot, "stack": stack, "oop_range": self.oop, "ip_range": self.ip,
            "threads": threads, "target_exploitability": target,
            "max_iterations": self.limits.max_iterations,
            "max_seconds": self.limits.max_seconds,
            "max_memory_mb": self.limits.max_memory_mb,
            "storage": self.limits.storage,
            "isomorphism": self.limits.isomorphism,
        });
        if let Some(custom) = &self.menus {
            custom.configure(&mut spec, count - 3)?;
        } else {
            self.simple_sizes(&mut spec, count)?;
        }
        serde_json::from_value(spec).map_err(|e| e.to_string())
    }

    fn simple_sizes(&self, spec: &mut serde_json::Value, count: usize) -> Result<(), String> {
        let mut bets = self
            .bets
            .splitn(3, ',')
            .map(|s| number(s, "each bet size"))
            .collect::<Result<Vec<_>, _>>()?;
        if bets.len() > 2 || bets.iter().any(|b| *b < 1.) {
            return Err("Enter one or two bet sizes in % of pot, like 50, 100. Minimum 1%.".into());
        }
        bets.sort_by(f32::total_cmp);
        let current = json!({"bet":bets,"allin":false});
        let later = json!({"bet":[LATER_BET_PERCENT],"allin":false});
        spec["raise_cap"] = 0.into();
        spec["allin_threshold"] = json!(0.95_f32);
        spec["river"] = later.clone();
        if count == 3 {
            spec["turn"] = later;
        }
        spec[match count {
            3 => "flop",
            4 => "turn",
            _ => "river",
        }] = current;
        Ok(())
    }

    // Copies in other tools and shared files keep the original ceiling.
    pub fn tree(&self) -> Result<Tree, String> {
        if self.limits.max_memory_mb > Limits::STANDARD_MIB {
            return Err(format!(
                "Only local Study supports more than {} MiB. Lower Memory in Solve settings first.",
                Limits::STANDARD_MIB
            ));
        }
        self.study_tree()
    }

    pub(super) fn study_tree(&self) -> Result<Tree, String> {
        self.check_size()?;
        let board = self.cards()?;
        let tree = Tree::new(self.spot(board.len())?).map_err(range_error)?;
        if let Some(menus) = &self.menus {
            menus.check_tree(&tree, board.len() - 3)?;
        }
        if tree
            .decisions()
            .iter()
            .any(|d| d.choices.len() > menus::MAX_ACTIONS)
        {
            return Err("Too many choices. Remove a bet or raise size.".into());
        }
        Ok(tree)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.study_tree().map(drop)
    }

    /// Only the new street's inputs go into Library. Keep the exact weighted
    /// combo strings from the solved line, including the closing check or call.
    pub fn next_street(&self, parent: &Study, line: &[String], card: Card) -> Result<Self, String> {
        let spot = parent.solved.next_spot(line, card)?;
        let mut menus = self.menus.clone();
        if let Some(menus) = &mut menus {
            menus.set_start(parent.board.len() + 1 - 3);
        }
        Ok(Self {
            board: spot.board,
            pot: chips(spot.pot),
            stack: chips(spot.stack),
            oop: spot.oop_range,
            ip: spot.ip_range,
            bets: LATER_BET_PERCENT.to_string(),
            menus,
            threads: spot.threads.to_string(),
            target: chips(spot.target_exploitability),
            limits: self.limits,
            line: Vec::new(),
        })
    }

    pub(super) fn goal(&self) -> Result<f32, String> {
        number(&self.target, "the target gap")
    }

    pub(super) fn live_session(&self, cancel: &AtomicBool) -> Result<CompactSession, String> {
        let method = self
            .limits
            .compact
            .ok_or("Choose Compact solver for live analysis.")?;
        let tree = self.study_tree()?;
        tree.decision(&self.line).map_err(|_| LINE_UNAVAILABLE)?;
        tree.compact_session(method.schedule(), self.limits.sharing(), cancel)
            .map_err(|error| compact_error(error, self.limits.max_memory_mb))
    }

    pub fn solve(&self) -> Result<Study, String> {
        if self.limits.compact.is_some() {
            self.run_compact(false, &AtomicBool::new(false), |_| {})
                .map_err(|e| e.message)
        } else {
            self.study(false, Tree::solve)
        }
    }

    pub(super) fn run_native(&self) -> Result<Study, Failure> {
        // Only recount a refused tree. Its error rounds to three decimal places
        // and does not distinguish a memory refusal from a node ceiling.
        self.solve().map_err(|message| {
            let mut failure = Failure::from(message);
            if failure.message.starts_with("tree exceeds the ")
                && failure.message.contains("MiB budget or node limit")
                && let Ok(tree) = self.study_tree()
                && let Ok((quote, retry)) = native_price(tree.spot().clone())
            {
                failure.retry_mib = retry;
                if retry.is_none() {
                    failure.ceiling = Some(if quote.total_mb > f64::from(Limits::LOCAL_MIB) {
                        Ceiling::Memory
                    } else {
                        Ceiling::Nodes
                    });
                }
                failure.message = format!(
                    "Native counted {} nodes, {:.3} MiB. Your {} MiB budget is unchanged.",
                    quote.tree_nodes, quote.total_mb, self.limits.max_memory_mb
                );
            }
            failure
        })
    }

    pub(super) fn run_compact(
        &self,
        guarded: bool,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Study, Failure> {
        let method = self
            .limits
            .compact
            .ok_or_else(|| "Choose Compact solver first.".to_string())?
            .schedule();
        let sharing = self.limits.sharing();
        let mut retry_mib = None;
        let mut ceiling = None;
        let mut study = self
            .study(false, |tree| {
                if guarded {
                    tree.solve_compact_guarded(method, sharing, cancel, notify)
                } else {
                    tree.solve_compact(method, sharing, cancel, notify)
                }
                .map_err(|error| {
                    // A regular solve can retry only at a complete price from this worker.
                    let budget = self.limits.max_memory_mb;
                    if !guarded
                        && let Some(("compact training with reports", mib)) = compact_price(&error)
                        && mib > budget as usize
                    {
                        if mib <= Limits::LOCAL_MIB as usize {
                            retry_mib = Some(mib as u32);
                        } else {
                            ceiling = Some(Ceiling::Memory);
                        }
                    }
                    compact_error(error, budget)
                })
            })
            .map_err(|message| Failure {
                message,
                retry_mib,
                ceiling,
            })?;
        study.guarded = guarded;
        Ok(study)
    }

    // Validate against the setup being saved, even when the selected line
    // also exists in a different solve. The readers never train.
    pub(super) fn snapshot(&self, solved: &Solved) -> Result<Vec<u8>, String> {
        if matches!(solved.method(), Method::Compact(info) if info.estimated_bytes > (Limits::COMPACT_MIB as usize) << 20)
        {
            return Err(
                "Wide results stay in this session. Use Save spot to save just the setup in Library.".into(),
            );
        }
        const MISMATCH: &str = "These results do not match the setup. Solve this spot again.";
        let tree = self.study_tree()?;
        tree.decision(&self.line).map_err(|_| LINE_UNAVAILABLE)?;
        let bytes = match (self.limits.compact, solved.method()) {
            (None, Method::Native) => solved.snapshot()?,
            (Some(_), Method::Compact(_)) => solved.compact_snapshot()?,
            _ => return Err(MISMATCH.into()),
        };
        self.restore_report(tree, &bytes).map_err(|_| MISMATCH)?;
        Ok(bytes)
    }

    fn restore_report(&self, tree: Tree, bytes: &[u8]) -> Result<Solved, String> {
        match self.limits.compact {
            Some(compact) => tree.restore_compact(bytes, compact.schedule(), self.limits.sharing()),
            None => tree.restore(bytes),
        }
    }

    pub fn restore(&self, bytes: &[u8]) -> Result<Study, String> {
        self.study(true, |tree| self.restore_report(tree, bytes))
    }

    fn study(
        &self,
        reopened: bool,
        solve: impl FnOnce(Tree) -> Result<Solved, String>,
    ) -> Result<Study, String> {
        let tree = self.study_tree()?;
        let board = self.cards()?;
        let entry = tree
            .decision(&self.line)
            .map_err(|_| LINE_UNAVAILABLE)?
            .index;
        Study::from_solved(solve(tree)?, entry, board, reopened)
    }
}

impl Study {
    pub(super) fn from_live(solved: Solved, line: &[String]) -> Result<Self, String> {
        let entry = solved
            .tree()
            .decision(line)
            .map_err(|_| LINE_UNAVAILABLE)?
            .index;
        let board = parse_board(&solved.tree().spot().board)?;
        Self::from_solved(solved, entry, board, false)
    }

    fn from_solved(
        solved: Solved,
        entry: usize,
        board: Vec<Card>,
        reopened: bool,
    ) -> Result<Self, String> {
        let result = solved.solution();
        let decisions = result
            .nodes
            .iter()
            .map(|node| Decision::new(&solved, node))
            .collect::<Result<_, _>>()?;
        Ok(Study {
            reopened,
            guarded: false,
            wide: false,
            entry,
            board,
            decisions,
            stopped: result.stopped,
            gap: result.exploitability_pct,
            iterations: result.iterations,
            mib: solved.estimate().total_mb,
            solved: Arc::new(solved),
        })
    }
}

pub fn chips(value: f32) -> String {
    if value > 0. && value < 0.001 {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

// Labels only. Keep chips() round-trip safe for setup fields and saved answers.
pub fn display_chips(value: f32) -> String {
    // Snap at most two f32 steps and less than half a fourth decimal place.
    // This is well below half the native spacing between actions (0.001 bb).
    for scale in [1., 10., 100., 1000., 10000.] {
        let rounded = ((f64::from(value) * scale).round() / scale) as f32;
        if rounded > 0.
            && value.to_bits().abs_diff(rounded.to_bits()) <= 2
            && (value - rounded).abs() < 0.00005
        {
            return chips(rounded);
        }
    }
    chips(value)
}

pub struct Study {
    pub reopened: bool,
    pub(super) guarded: bool,
    pub(super) wide: bool,
    pub entry: usize,
    pub solved: Arc<Solved>,
    pub board: Vec<Card>,
    pub decisions: Vec<Decision>,
    pub stopped: Stop,
    pub gap: f64,
    pub iterations: u32,
    pub mib: f64,
}

pub struct Decision {
    pub path: Vec<(usize, String)>,
    pub pot: f32,
    pub behind: f32,
    pub opponent_reach: f32,
    pub line_probability: f64,
    /// Conditional deal mass with no usable action values.
    pub missing_ev: f64,
    pub position: &'static str,
    pub actions: Vec<Action>,
    pub hands: Vec<Hand>,
    pub cells: Vec<Cell>,
    pub mix: Vec<f64>,
}

pub struct Hand {
    pub cards: [Card; 2],
    pub frequency: Vec<f32>,
    pub ev: Vec<f32>,
    pub weight: f32,
    /// Share of all legal deals here, before filtering unavailable EVs.
    pub deal_share: f64,
}

impl Hand {
    pub fn best_ev(&self) -> f32 {
        self.ev.iter().copied().fold(f32::NEG_INFINITY, f32::max)
    }

    pub fn loss(&self, action: usize) -> f32 {
        self.best_ev() - self.ev[action]
    }

    pub fn cell(&self) -> usize {
        class_index(self.cards)
    }
}

pub fn class_index([a, b]: [Card; 2]) -> usize {
    let (x, y) = (12 - rank(a), 12 - rank(b));
    let (high, low) = (x.min(y), x.max(y));
    let (r, c) = if suit(a) == suit(b) {
        (high, low)
    } else {
        (low, high)
    };
    r as usize * 13 + c as usize
}

pub struct Cell {
    pub indices: Vec<usize>,
    pub mix: Vec<f64>,
    pub deal_share: f64,
}

pub fn class(i: usize) -> String {
    let (r, c) = ((i / 13) as u8, (i % 13) as u8);
    let suffix = if r == c {
        ""
    } else if r < c {
        "s"
    } else {
        "o"
    };
    format!(
        "{}{}{suffix}",
        rank_char(12 - r.min(c)),
        rank_char(12 - r.max(c))
    )
}

impl Decision {
    pub fn amounts(&self) -> String {
        format!(
            "Pot {} bb   ·   {} bb behind",
            display_chips(self.pot),
            display_chips(self.behind)
        )
    }
    fn new(solved: &Solved, node: &NodeReport) -> Result<Self, String> {
        let tree = solved.tree();
        let mut index = 0;
        let mut path = Vec::new();
        let mut paid = [0.; 2];
        for step in &node.line {
            let parent = &tree.decisions()[index];
            let choice = parent.choice(step)?;
            let Next::Decision(child) = choice.next else {
                return Err("The requested line ends the street.".into());
            };
            index = child;
            paid[parent.player] = choice.action.amount;
            let seat = ["OOP", "IP"][parent.player];
            let (name, _) = super::paint::study_action(&choice.action, choice.column);
            path.push((child, format!("{seat} {name}")));
        }
        // Native amounts are street totals. Show the additional cost of a call.
        let mut actions = node.actions.clone();
        if let Some(call) = actions.iter_mut().find(|a| a.kind == Kind::Call) {
            call.amount -= paid[node.player];
        }
        let mut hands = Vec::new();
        let mut cells: Vec<_> = (0..169)
            .map(|_| Cell {
                indices: vec![],
                mix: vec![0.; node.actions.len()],
                deal_share: 0.,
            })
            .collect();
        let distribution = solved.distribution(index)?;
        let mut missing_ev = 0.;
        // The native order matches the report. Each probability already
        // includes both players' actions and all card removal.
        let actor = distribution
            .as_ref()
            .map_or(&[][..], |d| &d.hands[node.player]);
        for (combo, marginal) in node.combos.iter().zip(actor) {
            let deal_share = marginal.probability;
            if deal_share <= 0. {
                continue;
            }
            let Some(ev) = combo
                .ev
                .iter()
                .map(|e| e.filter(|v| v.is_finite()))
                .collect::<Option<Vec<_>>>()
            else {
                missing_ev += deal_share;
                continue;
            };
            let hand = Hand {
                cards: marginal.combo.cards,
                frequency: combo.strategy.clone(),
                ev,
                weight: combo.reach,
                deal_share,
            };
            let cell = &mut cells[hand.cell()];
            cell.indices.push(hands.len());
            cell.deal_share += deal_share;
            for (sum, &f) in cell.mix.iter_mut().zip(&hand.frequency) {
                *sum += deal_share * f64::from(f);
            }
            hands.push(hand);
        }
        for cell in cells.iter_mut().filter(|c| c.deal_share > 0.) {
            for value in &mut cell.mix {
                *value /= cell.deal_share;
            }
        }
        let line_probability = distribution.as_ref().map_or(0., |d| d.probability);
        // Never present the remaining EV rows as the full range.
        let mix = match distribution {
            Some(d) if missing_ev == 0. => d.actions.into_iter().map(|a| a.probability).collect(),
            _ => Vec::new(),
        };
        Ok(Self {
            path,
            pot: tree.spot().pot + paid[0] + paid[1],
            behind: tree.spot().stack - paid[node.player],
            opponent_reach: node.opponent_reach,
            line_probability,
            missing_ev,
            position: if node.player == 0 {
                "Out of position"
            } else {
                "In position"
            },
            actions,
            hands,
            cells,
            mix,
        })
    }

    pub fn example(&self) -> usize {
        self.hands
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let peak = |h: &Hand| h.frequency.iter().copied().fold(0., f32::max);
                peak(a).total_cmp(&peak(b))
            })
            .map_or(0, |(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_labels_keep_action_keys_and_small_prices_distinct() {
        let bet = 12_f32 * (120. / 100.);
        assert_eq!(chips(bet), "14.400001");
        assert_eq!(display_chips(bet), "14.4");
        assert_eq!(display_chips(12. + bet + bet), "40.8");
        assert_eq!(display_chips(2.4 * 3.), "7.2");
        for amount in [1e-9, 0.0011, 7.20001, 14.4011, 1000.0001] {
            assert_eq!(display_chips(amount), chips(amount));
        }
    }

    #[test]
    fn saved_river_keeps_both_reached_ranges_and_only_the_remaining_sizes() {
        let mut sizes = menus::Menus::new(1, "50");
        let river = sizes.streets[2].as_mut().unwrap();
        river[0].bets = "25".into();
        river[1].bets = "75".into();
        let setup = Setup {
            board: "Qh 9h 4d 2c".into(),
            oop: "AhAc,KK:0.5".into(),
            ip: "JJ,ATs".into(),
            menus: Some(Box::new(sizes)),
            line: vec!["check".into(), "bet:6".into()],
            ..Setup::default()
        };
        let parent = setup.solve().unwrap();
        let card = chop_solver::cards::parse_card("As").unwrap();
        let mut line = setup.line.clone();
        line.push("call".into());
        let expected = parent.solved.next_spot(&line, card).unwrap();
        let child = setup.next_street(&parent, &line, card).unwrap();
        let restored: Setup = serde_json::from_value(json!(child)).unwrap();
        assert!(restored.line.is_empty());
        let study = restored.solve().unwrap();
        let spot = study.solved.tree().spot();
        assert_eq!((spot.pot, spot.stack), (24., 30.));
        assert_eq!(spot.oop_range, expected.oop_range);
        assert_eq!(spot.ip_range, expected.ip_range);
        assert!(spot.turn.is_none() && spot.turn_ip.is_none());
        assert_eq!(spot.river.bet, [25.]);
        assert_eq!(spot.river_ip.as_ref().unwrap().bet, [75.]);
    }

    #[test]
    fn saved_limits_reach_the_solver_and_default_saves_keep_their_shape() {
        let mut saved = json!(Setup::default());
        assert!(saved.get("limits").is_none());
        let legacy: Setup = serde_json::from_value(saved.clone()).unwrap();
        let original = legacy.tree().unwrap();
        let spot = original.spot();
        assert_eq!(spot.max_iterations, 2000);
        assert_eq!(spot.max_seconds, Some(15.));
        assert_eq!(spot.max_memory_mb, 1536);
        assert_eq!(spot.storage, chop_solver::cells::Storage::F32);
        assert!(spot.isomorphism);

        saved["limits"] = json!({
            "max_iterations": 1, "max_seconds": 5, "max_memory_mb": 32,
            "storage": "i16", "isomorphism": false
        });
        let restored: Setup = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(json!(restored), saved);
        let study = restored.solve().unwrap();
        assert_eq!(study.iterations, 1);
        assert_eq!(study.stopped, Stop::Iterations);
        let spot = study.solved.tree().spot();
        assert_eq!(spot.max_seconds, Some(5.));
        assert_eq!(spot.max_memory_mb, 32);
        assert_eq!(spot.storage, chop_solver::cells::Storage::I16);
        assert!(!spot.isomorphism);
        saved["limits"]["extra"] = true.into();
        assert!(serde_json::from_value::<Setup>(saved).is_err());
    }

    #[test]
    fn saved_compact_keys_select_the_named_update_rule() {
        for (key, name) in [
            ("stock", "Stock"),
            ("hs-15", "HS-15"),
            ("hs-30", "HS-30"),
            ("cfr-plus", "CFR+"),
            ("dcfr-plus", "DCFR+"),
            ("dcfr", "DCFR"),
            ("pcfr-plus", "PCFR+"),
            ("pdcfr-plus", "PDCFR+"),
            ("half", "Half"),
        ] {
            let method: Compact = serde_json::from_value(json!(key)).unwrap();
            assert_eq!(schedule_name(method.schedule()), name);
            assert_eq!(json!(method), key);
        }
        assert!(serde_json::from_value::<Compact>(json!("unknown")).is_err());
    }

    #[test]
    fn local_memory_is_independent_of_the_sharing_limit() {
        let mut setup = super::super::library::CATCH.setup();
        setup.limits.max_memory_mb = Limits::LOCAL_MIB;
        assert!(setup.validate().is_ok());
        assert!(setup.tree().is_err());
        setup.limits.compact = Some(Compact::Stock);
        let solved = setup.solve().unwrap().solved;
        let saved = setup.snapshot(&solved).unwrap();
        let reopened = setup.restore(&saved).unwrap();
        assert_eq!(
            reopened.solved.tree().spot().max_memory_mb,
            wsolver::MAX_SOLVE_MIB
        );
        assert!(setup.tree().is_err());
        setup.limits.max_memory_mb = Limits::LOCAL_MIB + 1;
        assert!(setup.validate().is_err());
    }

    #[test]
    fn compact_spots_reopen_with_their_schedule_but_never_with_native_results() {
        let mut setup = super::super::library::CATCH.setup();
        let native = setup.solve().unwrap().solved.snapshot().unwrap();
        setup.limits.compact = Some(Compact::Hs15);
        let mut reopened: Setup = serde_json::from_value(json!(setup)).unwrap();
        assert!(reopened.restore(&native).is_err());
        let study = reopened.solve().unwrap();
        assert_eq!(study.solved.solution().nodes[study.entry].line, setup.line);
        assert!(matches!(study.solved.method(), Method::Compact(info)
                if matches!(info.schedule, TrainingMethod::Standard(Schedule::Hs15))
                    && info.requested == Mode::Suits));
        let bytes = reopened.snapshot(&study.solved).unwrap();
        let restored = reopened.restore(&bytes).unwrap();
        assert!(restored.reopened);
        assert_eq!(restored.entry, study.entry);
        assert_eq!(restored.solved.compact_snapshot().unwrap(), bytes);

        reopened.limits.compact = None;
        assert!(reopened.snapshot(&study.solved).is_err());
        assert!(reopened.restore(&bytes).is_err());
        reopened.limits.compact = Some(Compact::Stock);
        assert!(reopened.restore(&bytes).is_err());
        assert!(reopened.snapshot(&study.solved).is_err());
        reopened.limits.compact = Some(Compact::Hs15);
        reopened.limits.isomorphism = false;
        assert!(reopened.restore(&bytes).is_err());
        reopened.limits.isomorphism = true;
        reopened.pot = "11".into();
        assert!(reopened.snapshot(&study.solved).is_err());
        reopened.limits.storage = Storage::I16;
        assert!(reopened.validate().is_err());
    }

    #[test]
    fn raised_line_round_trips_with_the_river_menu_and_additional_call_price() {
        let mut sizes = menus::Menus::new(1, "50");
        let turn = sizes.streets[1].as_mut().unwrap();
        turn[1].bets = "75".into();
        turn[1].raises = "3".into();
        sizes.streets[2].as_mut().unwrap()[0].bets = "25".into();
        let input = Setup {
            board: "Qs 9h 4d 2c".into(),
            pot: "10".into(),
            stack: "40".into(),
            oop: "KK,33".into(),
            ip: "AA,JJ".into(),
            menus: Some(Box::new(sizes)),
            line: vec!["bet:5".into(), "raise:15".into()],
            ..Setup::default()
        };
        let restored: Setup = serde_json::from_value(json!(input)).unwrap();
        let study = restored.solve().unwrap();
        let tree = study.solved.tree();
        assert_eq!(tree.spot().river.bet, [25.]);
        assert_eq!(tree.spot().river_ip.as_ref().unwrap().bet, [50.]);
        assert!(tree.decision(&["check", "bet:7.5"]).is_ok());
        let facing = &study.decisions[study.entry];
        assert_eq!((facing.pot, facing.behind), (30., 35.));
        assert_eq!(facing.actions.len(), 2);
        assert_eq!(facing.actions[1].amount, 10.);
    }

    #[test]
    fn short_stack_practice_shows_one_price_and_grades_only_dealable_hands() {
        let input = Setup {
            pot: "10".into(),
            stack: "5".into(),
            oop: "KhKs,3d3s,AhAs".into(),
            ip: "AhQh,AhQd".into(),
            line: vec!["check".into(), "allin".into()],
            ..Setup::default()
        };
        let study = input.solve().unwrap();
        assert_eq!(study.decisions.len(), 4);
        let tree = study.solved.tree();
        let direct = tree.decision(&["allin"]).unwrap();
        let checked = tree.decision(&["check", "allin"]).unwrap();
        assert_ne!(direct.index, checked.index);
        assert_eq!(study.entry, checked.index);
        assert_eq!(study.decisions[checked.index].pot, 15.);
        let root = &study.decisions[0];
        assert_eq!(root.hands.len(), 2);
        assert!(root.cells[0].indices.is_empty());
        let kings = root.hands.iter().find(|h| class(h.cell()) == "KK").unwrap();
        assert_eq!(kings.loss(1), 0.);
        assert!(kings.loss(0) > 0.);

        let near_shove = Setup {
            stack: "10".into(),
            bets: "94, 95".into(),
            ..input
        };
        let study = near_shove.solve().unwrap();
        let tree = study.solved.tree();
        assert!(tree.decision(&["bet:9.4"]).is_ok());
        assert!(tree.decision(&["allin"]).is_ok());
        assert!(tree.decision(&["bet:9.5"]).is_err());
    }
}
