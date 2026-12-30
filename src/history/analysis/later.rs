//! Price one recorded move against a fresh, fixed Compact opponent.
pub(crate) mod report;

use super::{Analysis, Decision, Grade, Position, Stop, parse_card};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::{
    Spot,
    navigation::Tree,
    postflop::{ContinuationAction, Preflight, Progress, Selection, Trainer, Trial, sharing::Mode},
};

/// Stable keys for one-shot runs with an exact hand price.
#[derive(Clone, Copy)]
pub(crate) struct Choice {
    pub(crate) trial: Trial,
    pub(crate) title: &'static str,
    pub(crate) key: &'static str,
}

pub(crate) fn choices() -> impl Iterator<Item = Choice> {
    wsolver::postflop::update::METHODS
        .iter()
        .map(|&(m, title, key)| Choice {
            trial: m.into(),
            title,
            key,
        })
        .chain([Choice {
            trial: Trial::Wop,
            title: "WOP-CFR",
            key: "wop-cfr",
        }])
}

pub(crate) struct Report {
    pub(crate) target: f32,
    pub(crate) estimated_bytes: usize,
    pub(crate) wall_seconds: f64,
    pub(crate) actions: Vec<ContinuationAction>,
    pub(crate) recorded: usize,
    pub(crate) progress: Progress,
    pub(crate) stop: Stop,
    pub(crate) joint: f64,
    pub(crate) own: f32,
    pub(crate) compatible: f64,
}

const MISMATCH: &str =
    "The exact seats, wagers or recorded move could not be matched. Keep the original grade.";

// History tokens use decimal bb. Resolve them to actual f32 menu keys only
// after checking cent precision, each actor and each exact street commitment.
fn line(spot: &mut Spot, d: &Decision, recorded: usize) -> Result<Vec<String>, String> {
    super::check_pair(d, &spot.oop_range, &spot.ip_range)?;
    if spot.lines != d.study_lines().ok_or(MISMATCH)?
        || spot.board != d.board.join(" ")
        || spot.pot != d.pot_start_bb as f32
        || spot.stack != d.stack_start_bb as f32
    {
        return Err(MISMATCH.into());
    }
    if !spot.locks.is_empty() {
        return Err("This comparison needs an unlocked model. A forced strategy can restrict later choices.".into());
    }
    spot.lines.clear();
    let tree = Tree::new(spot.clone())?;
    let mut path = Vec::new();
    for (index, step) in d.line.iter().chain([&d.observed]).enumerate() {
        let node = tree.decision(&path)?;
        if step.seat != [d.oop.seat, d.ip.seat][node.player] {
            return Err(MISMATCH.into());
        }
        let mut matches = node
            .choices
            .iter()
            .filter(|c| c.action.kind == step.kind && c.action.amount == step.to_bb as f32);
        let choice = matches.next().ok_or(MISMATCH)?;
        if matches.next().is_some() {
            return Err(MISMATCH.into());
        }
        if index < d.line.len() {
            path.push(choice.key.clone());
        } else if choice.column != recorded {
            return Err(MISMATCH.into());
        }
    }
    Ok(path)
}

/// Frozen inputs for one or more fresh training runs on a graded decision.
pub(crate) struct Input {
    model: serde_json::Value,
    decision: Decision,
    recorded: usize,
}

pub(crate) const TIGHT_TARGET: f64 = 0.001;
impl Input {
    /// Lower the stop threshold alone. The planned horizon also determines
    /// the weights in HS-15 and HS-30, so it stays fixed.
    pub(crate) fn tighter(mut self) -> Result<Self, String> {
        let target = self.model["target_exploitability"]
            .as_f64()
            .ok_or(MISMATCH)?;
        if target as f32 <= TIGHT_TARGET as f32 {
            return Err(format!(
                "The grade already requests {TIGHT_TARGET}% of pot or tighter."
            ));
        }
        self.model["target_exploitability"] = TIGHT_TARGET.into();
        Ok(self)
    }

    pub(crate) fn from_grade(grade: &Analysis) -> Result<Self, String> {
        let Grade::Graded {
            observed_index,
            actions,
            ..
        } = &grade.grade
        else {
            return Err("Grade the recorded decision before comparing later play.".into());
        };
        let observed = &grade.decision.observed;
        let action = actions.get(*observed_index).ok_or(MISMATCH)?;
        if action.kind != observed.kind || action.to_bb != observed.to_bb as f32 {
            return Err(MISMATCH.into());
        }
        Ok(Self {
            model: grade.spot.clone(),
            decision: grade.decision.clone(),
            recorded: *observed_index,
        })
    }

    pub(crate) fn run(&self, trial: Trial, cancel: &AtomicBool) -> Result<Report, String> {
        let start = Instant::now();
        let d = &self.decision;
        let recorded = self.recorded;
        let mut spot: Spot = serde_json::from_value(self.model.clone()).map_err(|_| MISMATCH)?;
        let path = line(&mut spot, d, recorded)?;
        let keys: Vec<_> = path.iter().map(String::as_str).collect();
        let [a, b] = &d.hero_cards;
        let selection = Selection {
            line: &keys,
            player: usize::from(d.hero == Position::Ip),
            cards: [parse_card(a)?, parse_card(b)?],
        };
        let target = spot.target_exploitability;
        let budget = spot.max_seconds.ok_or(MISMATCH)?;
        let remaining = || {
            let seconds = budget - start.elapsed().as_secs_f64();
            if seconds <= 0. {
                return Err("Time limit reached before training. Try narrower ranges.");
            }
            Ok(Some(seconds))
        };
        spot.max_seconds = remaining()?;
        let bytes = Preflight::new(spot.clone(), Mode::Physical, cancel)?
            .trial_continuation_bytes(trial, selection)?;
        if bytes > spot.max_memory_mb << 20 {
            return Err("This comparison exceeds the memory budget. Try narrower ranges.".into());
        }
        spot.max_seconds = remaining()?;
        let r = Trainer::new(spot, cancel)?.run_trial_with_continuation(
            trial,
            selection,
            cancel,
            |_| {},
        )?;
        Ok(Report {
            target,
            estimated_bytes: bytes,
            wall_seconds: start.elapsed().as_secs_f64(),
            actions: r.actions,
            recorded,
            progress: r.outcome.progress,
            stop: r.outcome.stopped,
            joint: r.joint_probability,
            own: r.own_reach,
            compatible: r.compatible_reach,
        })
    }
}
