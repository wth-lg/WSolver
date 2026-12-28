//! One independent Compact measurement owned by the current individual grade.
mod view;

use super::*;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use wsolver::{
    Spot,
    navigation::Tree,
    postflop::{
        ContinuationAction, Preflight, Progress, Selection, Trainer, sharing::Mode,
        update::Schedule,
    },
};

struct Report {
    actions: Vec<ContinuationAction>,
    recorded: usize,
    progress: Progress,
    stop: Stop,
    joint: f64,
    own: f32,
    compatible: f64,
}

type Answer = Result<Report, String>;

#[derive(Default)]
pub(super) struct Comparison {
    job: Option<(Arc<AtomicBool>, Receiver<Answer>)>,
    answer: Option<Answer>,
}

impl Drop for Comparison {
    fn drop(&mut self) {
        self.close();
    }
}

impl Comparison {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn close(&mut self) {
        if let Some((cancel, _)) = &self.job {
            cancel.store(true, Ordering::Relaxed);
        }
        self.answer = None;
    }

    pub fn start(&mut self, ctx: &Context, grade: &Analysis, recorded: usize) {
        let d = grade.decision.clone();
        let input = grade.spot.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.job = Some((cancel.clone(), rx));
        ctx.request_discard("Compare later play");
        let ctx = ctx.clone();
        thread::spawn(move || {
            let answer = solve(input, &d, recorded, &cancel);
            let _ = tx.send(answer);
            ctx.request_repaint();
        });
    }

    // A cancelled worker keeps the solve slot until its reply drains.
    pub fn poll(&mut self) {
        let Some((cancel, rx)) = &self.job else {
            return;
        };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("The comparison stopped. Try smaller ranges.".into())
            }
        };
        if !cancel.load(Ordering::Relaxed) {
            self.answer = Some(answer);
        }
        self.job = None;
    }
}

const MISMATCH: &str =
    "The exact seats, wagers or recorded move could not be matched. Keep the original grade.";

// History tokens use decimal bb. Resolve them to actual f32 menu keys only
// after checking cent precision, each actor and each exact street commitment.
fn line(spot: &mut Spot, d: &Decision, recorded: usize) -> Result<Vec<String>, String> {
    analysis::check_pair(d, &spot.oop_range, &spot.ip_range)?;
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

fn solve(input: serde_json::Value, d: &Decision, recorded: usize, cancel: &AtomicBool) -> Answer {
    let start = Instant::now();
    let mut spot: Spot = serde_json::from_value(input).map_err(|_| MISMATCH)?;
    let path = line(&mut spot, d, recorded)?;
    let keys: Vec<_> = path.iter().map(String::as_str).collect();
    let [a, b] = &d.hero_cards;
    let selection = Selection {
        line: &keys,
        player: usize::from(d.hero == Position::Ip),
        cards: [parse_card(a)?, parse_card(b)?],
    };
    let method = Schedule::Stock;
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
        .continuation_bytes(method, selection)?;
    if bytes > spot.max_memory_mb << 20 {
        return Err("This comparison exceeds the memory budget. Try narrower ranges.".into());
    }
    spot.max_seconds = remaining()?;
    let r = Trainer::new(spot, cancel)?.run_with_continuation(method, selection, cancel, |_| {})?;
    Ok(Report {
        actions: r.actions,
        recorded,
        progress: r.outcome.progress,
        stop: r.outcome.stopped,
        joint: r.joint_probability,
        own: r.own_reach,
        compatible: r.compatible_reach,
    })
}
