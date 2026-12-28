//! Compare one decision in fresh next-street solves. All probabilities
//! condition on the completed parent line, even when its target was missed.
//! A child's gap applies to its game, not to any one hand or decision.

use super::{Options, Progress, count};
use crate::{
    Stop,
    navigation::{Action, Method, Solved, Tree},
};
use chop_solver::{cards::Card, cells::Storage};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

#[derive(Debug)]
pub struct Strategy {
    /// In [Report::actions] order, conditional on the decision and selection.
    pub frequencies: Vec<f64>,
    /// Actor's net chips from the child street start. Only hands with a
    /// finite value for every played action contribute to this mean.
    pub ev: Option<f64>,
    /// Fraction of the strategy's deal mass included in the EV.
    pub ev_share: f64,
}

#[derive(Debug)]
pub enum Status {
    Masked,
    Cancelled,
    TimeLimit,
    Failed(String),
    MissedTarget,
    /// No deal reaches the line, or the selected hand has zero share there.
    Unreached,
    /// The selected hand is absent from this card's legal starting deals.
    Blocked,
    Complete(Strategy),
}

#[derive(Debug)]
pub struct Measurement {
    pub stopped: Stop,
    pub iterations: u32,
    pub gap_pct: f64,
    /// Includes actual Compact storage, which can differ by card.
    pub method: Method,
}

impl Measurement {
    fn met(&self, target: f32) -> bool {
        self.stopped == Stop::Target && self.gap_pct <= f64::from(target)
    }
}

#[derive(Debug)]
pub struct Row {
    pub card: Card,
    /// P(card) before applying the mask or hand filter.
    pub probability: f64,
    pub measurement: Option<Measurement>,
    /// P(child line | card), measured only for target-met children.
    pub line_probability: Option<f64>,
    /// Actor's P(selection | card, child line). One for the whole range
    /// on a reached line. Undefined when the line has no support.
    pub hand_probability: Option<f64>,
    pub status: Status,
}

impl Row {
    /// P(card, child line, selection). Unknown if the child wasn't measured
    /// to target. A known zero line needs no conditional hand probability.
    pub fn joint_mass(&self) -> Option<f64> {
        let line = self.line_probability?;
        if line == 0. {
            return Some(0.);
        }
        let hand = self.hand_probability?;
        let mass = self.probability * line * hand;
        (hand == 0. || (mass.is_finite() && mass > 0.)).then_some(mass)
    }
}

#[derive(Debug)]
pub struct Report {
    pub parent_line: Vec<String>,
    pub parent_stop: Stop,
    pub parent_gap_pct: f64,
    pub parent_method: Method,
    /// Child stopping target in percent of the child starting pot.
    pub target_pct: f32,
    /// Input precision retained for each child.
    pub storage: Storage,
    pub pot: f32,
    pub stack: f32,
    pub line: Vec<String>,
    /// OOP = 0, IP = 1.
    pub player: usize,
    pub hand: Option<[Card; 2]>,
    /// Exact keys and street commitment amounts in legal column order.
    pub actions: Vec<(String, Action)>,
    /// Every positive-chance card, even if skipped or blocked for this hand.
    pub rows: Vec<Row>,
    /// Card probability selected by the mask, regardless of results.
    pub selected_mass: f64,
    /// Selected card probability trained to target, including zero support.
    pub target_mass: f64,
    /// Joint mass with a usable strategy for the requested selection.
    pub reached_mass: f64,
    /// Part of reached_mass with usable EVs.
    pub ev_mass: f64,
    /// Frequencies use reached_mass. EV uses only ev_mass. No mean if the
    /// selected hands never reach this decision on a target-met card.
    pub mean: Option<Strategy>,
    /// Wall time including setup, callbacks, solving and extraction.
    pub seconds: f64,
}

/// Compare a child decision after a parent check-through or call ending in
/// a deal. Use exact navigation keys, `&[]` for the child root and either
/// card order for a holding. Off-tree paths are errors, even with an empty mask.
///
/// Set [Options::strategy] for child limits and the mask. Each child uses
/// the parent's engine and Compact rule and sharing request. Locks end at
/// the deal. Solves run serially with one worker pool at a time. Return false
/// before a selected card to cancel the rest. Progress counts selected cards
/// only, including earlier misses and failures. Compact also polls `cancel`
/// during training. Native can only be interrupted between solves. Time limits
/// are cooperative and setup or a final measurement can overrun them.
pub fn compare(
    parent: &Solved,
    parent_line: &[impl AsRef<str>],
    line: &[&str],
    hand: Option<[Card; 2]>,
    options: Options<'_>,
    cancel: &AtomicBool,
    mut proceed: impl FnMut(Progress) -> bool,
) -> Result<Report, String> {
    let start = Instant::now();
    options.validate()?;
    let budget = options.strategy.ok_or("provide a child strategy budget")?;
    if hand.is_some_and(|[a, b]| a == b || a >= 52 || b >= 52) {
        return Err("choose two distinct cards from the deck".into());
    }
    let deal = count::distribution(parent, parent_line, false)?;
    let tree = Tree::new(parent.next_spot(parent_line, deal.cards[0].0)?)?;
    let node = tree.decision(line)?;
    let mut report = Report {
        parent_line: parent_line.iter().map(|s| s.as_ref().to_owned()).collect(),
        parent_stop: parent.solution().stopped,
        parent_gap_pct: parent.solution().exploitability_pct,
        parent_method: *parent.method(),
        target_pct: budget.target_pct,
        storage: tree.spot().storage,
        pot: deal.pot,
        stack: deal.stack,
        line: node.line.clone(),
        player: node.player,
        hand,
        actions: node
            .choices
            .iter()
            .map(|c| (c.key.clone(), c.action))
            .collect(),
        rows: Vec::with_capacity(deal.cards.len()),
        selected_mass: 0.,
        target_mass: 0.,
        reached_mass: 0.,
        ev_mass: 0.,
        mean: None,
        seconds: 0.,
    };
    drop(tree);

    let selected = |card| budget.cards.is_none_or(|mask| mask.contains(&card));
    let total = deal
        .cards
        .iter()
        .filter(|(card, _)| selected(*card))
        .count();
    let mut completed = 0;
    let mut cancelled = false;
    let mut sum = Mix::new(report.actions.len());
    for (card, probability) in deal.cards {
        let mut row = Row {
            card,
            probability,
            measurement: None,
            line_probability: None,
            hand_probability: None,
            status: Status::Masked,
        };
        if selected(card) {
            report.selected_mass += probability;
            cancelled |= cancel.load(Ordering::Relaxed);
            if !cancelled && start.elapsed().as_secs_f64() < options.max_seconds {
                cancelled = !proceed(Progress {
                    completed,
                    total,
                    card,
                });
            }
            row.status = if cancelled || cancel.load(Ordering::Relaxed) {
                Status::Cancelled
            } else {
                report
                    .evaluate(parent, &mut row, options, start, cancel)
                    .unwrap_or_else(Status::Failed)
            };
            cancelled |= matches!(row.status, Status::Cancelled);
            if row
                .measurement
                .as_ref()
                .is_some_and(|m| m.met(report.target_pct))
            {
                report.target_mass += probability;
            }
            if let Status::Complete(strategy) = &row.status {
                sum.add(
                    row.joint_mass().unwrap(),
                    strategy.frequencies.iter().copied(),
                    strategy.ev,
                    strategy.ev_share,
                );
            }
            completed += 1;
        }
        report.rows.push(row);
    }
    report.reached_mass = sum.mass;
    report.ev_mass = sum.priced;
    report.mean = sum.finish();
    report.seconds = start.elapsed().as_secs_f64();
    Ok(report)
}

impl Report {
    fn evaluate(
        &self,
        parent: &Solved,
        row: &mut Row,
        options: Options<'_>,
        start: Instant,
        cancel: &AtomicBool,
    ) -> Result<Status, String> {
        let budget = options.strategy.unwrap();
        let child = Instant::now();
        let remaining = || {
            (options.max_seconds - start.elapsed().as_secs_f64())
                .min(budget.max_seconds - child.elapsed().as_secs_f64())
        };
        if remaining() <= 0. {
            return Ok(Status::TimeLimit);
        }
        let mut spot = parent.next_spot(&self.parent_line, row.card)?;
        spot.max_iterations = budget.max_iterations;
        spot.target_exploitability = budget.target_pct;
        spot.threads = options.threads;
        spot.max_memory_mb = budget.max_memory_mb;
        spot.root_values = false;
        let limit = remaining();
        if limit <= 0. {
            return Ok(Status::TimeLimit);
        }
        spot.max_seconds = Some(limit);
        let tree = Tree::new(spot)?;
        let node = tree.decision(&self.line)?;
        if node.player != self.player
            || !node
                .choices
                .iter()
                .map(|c| (&c.key, c.action))
                .eq(self.actions.iter().map(|(k, a)| (k, *a)))
        {
            return Err("child player or action columns differ".into());
        }
        let index = node.index;
        if cancel.load(Ordering::Relaxed) {
            return Ok(Status::Cancelled);
        }
        if remaining() <= 0. {
            return Ok(Status::TimeLimit);
        }
        let result = match self.parent_method {
            Method::Native => tree.solve(),
            Method::Compact(info) => {
                tree.solve_compact(info.schedule, info.requested, cancel, |_| {})
            }
        };
        if cancel.load(Ordering::Relaxed) {
            return Ok(Status::Cancelled);
        }
        let solved = match result {
            // Compact has no Stop to return before the first measurement.
            Err(e) if e == "time limit reached before a complete measurement" => {
                return Ok(Status::TimeLimit);
            }
            other => other?,
        };
        let s = solved.solution();
        let measurement = row.measurement.insert(Measurement {
            stopped: s.stopped,
            iterations: s.iterations,
            gap_pct: s.exploitability_pct,
            method: *solved.method(),
        });
        if s.stopped == Stop::Deadline {
            return Ok(Status::TimeLimit);
        }
        if !measurement.met(self.target_pct) {
            return Ok(Status::MissedTarget);
        }
        self.project(&solved, index, row)
    }

    fn project(&self, solved: &Solved, index: usize, row: &mut Row) -> Result<Status, String> {
        let Some(dist) = solved.distribution(index)? else {
            row.line_probability = Some(0.);
            return Ok(Status::Unreached);
        };
        row.line_probability = Some(dist.probability);
        let mut mix = Mix::new(self.actions.len());
        let mut present = false;
        for (hand, combo) in dist.hands[self.player]
            .iter()
            .zip(&solved.solution().nodes[index].combos)
        {
            if self
                .hand
                .is_some_and(|[a, b]| !hand.combo.holds(a) || !hand.combo.holds(b))
            {
                continue;
            }
            present = true;
            if hand.probability == 0. {
                continue;
            }
            let ev = combo
                .strategy
                .iter()
                .zip(&combo.ev)
                .filter(|(p, _)| **p > 0.)
                .map(|(&p, v)| {
                    v.filter(|x| x.is_finite())
                        .map(|x| f64::from(p) * f64::from(x))
                })
                .sum();
            mix.add(
                hand.probability,
                combo.strategy.iter().copied().map(f64::from),
                ev,
                1.,
            );
        }
        row.hand_probability = Some(if self.hand.is_some() { mix.mass } else { 1. });
        if !present {
            return Ok(Status::Blocked);
        }
        let Some(strategy) = mix.finish() else {
            return Ok(Status::Unreached);
        };
        if row.joint_mass().is_none() || strategy.frequencies.iter().any(|p| !p.is_finite()) {
            return Err("decision weight or strategy outside numerical range".into());
        }
        Ok(Status::Complete(strategy))
    }
}

// The same weighted mean combines hands within a card and cards within a report.
struct Mix {
    mass: f64,
    priced: f64,
    ev: f64,
    frequencies: Vec<f64>,
}

impl Mix {
    fn new(n: usize) -> Self {
        Self {
            mass: 0.,
            priced: 0.,
            ev: 0.,
            frequencies: vec![0.; n],
        }
    }

    fn add(
        &mut self,
        weight: f64,
        frequencies: impl Iterator<Item = f64>,
        ev: Option<f64>,
        share: f64,
    ) {
        self.mass += weight;
        for (sum, p) in self.frequencies.iter_mut().zip(frequencies) {
            *sum += weight * p;
        }
        if let Some(ev) = ev {
            self.priced += weight * share;
            self.ev += weight * share * ev;
        }
    }

    fn finish(self) -> Option<Strategy> {
        (self.mass > 0.).then(|| Strategy {
            frequencies: self
                .frequencies
                .into_iter()
                .map(|p| p / self.mass)
                .collect(),
            ev: (self.priced > 0.).then(|| self.ev / self.priced),
            ev_share: self.priced / self.mass,
        })
    }
}

#[test]
fn the_callers_own_hand_conditions_the_bet_across_cards() {
    use chop_solver::cards::parse_card;
    let spot = crate::from_json(
        br#"{
        "board":"Qs9h4d2c","pot":10,"stack":30,
        "oop_range":"AsAd:0.5,8d8h","ip_range":"AsAc,KhKc",
        "turn":{"bet":[],"allin":false},"river":{"bet":[50],"allin":false},
        "raise_cap":0,"target_exploitability":100,"max_iterations":1
    }"#,
    )
    .unwrap();
    let parent = Tree::new(spot).unwrap().solve().unwrap();
    let [ace, eight, blank, club] = ["As", "8d", "3c", "Ac"].map(|s| parse_card(s).unwrap());
    let budget = super::Budget {
        target_pct: 100.,
        max_iterations: 1,
        max_seconds: 5.,
        max_memory_mb: 64,
        cards: Some(&[ace, eight, blank]),
    };
    let options = Options {
        strategy: Some(budget),
        ..Options::default()
    };
    let report = compare(
        &parent,
        &["check", "check"],
        &["bet:5"],
        Some([club, ace]),
        options,
        &AtomicBool::new(false),
        |_| true,
    )
    .unwrap();
    // On 8d only AsAd survives for OOP. AsAc is therefore blocked on
    // both As and 8d. On 3c the only matching deal is 88 vs AA, and
    // half of it bets. All three cards count toward trained coverage.
    assert_eq!(report.player, 1);
    assert_eq!(report.rows.len(), 48);
    assert!((report.target_mass - 4. / 110.).abs() < 1e-14);
    assert!((report.reached_mass - 0.5 / 110.).abs() < 1e-14);
    assert_eq!(report.mean.unwrap().frequencies, [0.5, 0.5]);
}
