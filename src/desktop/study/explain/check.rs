//! A disposable second solve of the selected physical hand.
mod display;
use super::*;
use crate::desktop::model::{Compact, schedule_name};
use std::{collections::BTreeMap, sync::Weak};
use wsolver::{
    navigation::{Method, Solved, Tree, distribution::Distribution},
    postflop::{
        sharing::Mode,
        update::{Method as Training, Predictive},
    },
};

pub(super) struct View {
    method: Compact,
    job: Option<Job>,
    result: Option<Result<Report, String>>,
}

struct Job {
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Report, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

type Swing = ([Card; 2], [f64; 2]);

struct Report {
    gap: f64,
    stop: Stop,
    rounds: u32,
    reach: f64,
    hand: Result<Hand, &'static str>,
    opponents: Vec<Swing>,
}

pub(super) fn control(ui: &Ui, r: Rect, name: &str, accent: Option<Color32>) -> bool {
    let clicked = button(ui, r, name, accent);
    if ui.memory(|m| m.has_focus(ui.make_persistent_id(name))) {
        outline(ui, r.expand(2.), 10, TEXT);
    }
    clicked
}

impl View {
    pub(super) fn new(study: &Study) -> Self {
        let method = match study.solved.method() {
            Method::Compact(info)
                if matches!(info.schedule, Training::Predictive(Predictive::PdcfrPlus)) =>
            {
                Compact::Stock
            }
            _ => Compact::PdcfrPlus,
        };
        Self {
            method,
            job: None,
            result: None,
        }
    }

    pub(super) fn cancel(&self) -> bool {
        if let Some(job) = &self.job {
            job.stop.store(true, Ordering::Relaxed);
            return true;
        }
        false
    }

    fn start(&mut self, ctx: &Context, solved: Arc<Solved>, index: usize, cards: [Card; 2]) {
        let (tx, rx) = mpsc::sync_channel(1);
        let stop = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            stop: stop.clone(),
            rx,
        });
        self.result = None;
        let method = self.method;
        let worker = Arc::new(());
        ctx.data_mut(|data| data.insert_temp(slot(), Arc::downgrade(&worker)));
        let ctx = ctx.clone();
        let _ = thread::Builder::new().spawn(move || {
            let result = compare(&solved, index, cards, method, &stop);
            drop(worker);
            if tx.send(result).is_ok() {
                ctx.request_repaint();
            }
        });
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(job) = &self.job else { return };
        let result = match job.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("Could not run this check. Try again.".into()),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
        };
        self.result = Some(if job.stop.load(Ordering::Relaxed) {
            Err("Check cancelled. Your study is unchanged.".into())
        } else {
            result
        });
        self.job = None;
    }
}

// Share the Study worker slot with What if? while a cancelled job winds down.
fn slot() -> Id {
    Id::unique("What if worker")
}

fn compare(
    original: &Solved,
    index: usize,
    cards: [Card; 2],
    method: Compact,
    stop: &AtomicBool,
) -> Result<Report, String> {
    let spot = original.tree().spot();
    let sharing = match original.method() {
        Method::Compact(info) => info.requested,
        Method::Native if spot.isomorphism => Mode::Suits,
        Method::Native => Mode::Physical,
    };
    let fresh = Tree::new(spot.clone())?.solve_compact(method.schedule(), sharing, stop, |_| {}).map_err(|error| {
        if error.ends_with("above max_memory_mb") {
            "This check exceeds the memory limit. Choose a lighter method or raise Memory in Solve settings and solve Study again.".to_owned()
        } else { error }
    })?;
    let source = &original.tree().decisions()[index];
    let node = fresh.tree().decision(&source.line)?;
    if node.player != source.player || node.choices.len() != source.choices.len() {
        return Err("The player or action menu changed. Cannot compare.".into());
    }
    let mut columns = Vec::new();
    for choice in &source.choices {
        let other = node.choice(&choice.key)?;
        if other.action != choice.action {
            return Err("The action prices differ. Cannot compare.".into());
        }
        columns.push(other.column);
    }

    let solution = fresh.solution();
    let mut report = Report {
        gap: solution.exploitability_pct,
        stop: solution.stopped,
        rounds: solution.iterations,
        reach: 0.,
        hand: Err("No deals reach this line in the new solve."),
        opponents: vec![],
    };
    let Some(after) = fresh.distribution(node.index)? else {
        return Ok(report);
    };
    report.reach = after.probability;
    // Each distribution is in its own report's combo order. Match across
    // solves by both cards, even when several hands share a grid cell.
    let Some((marginal, row)) = after.hands[node.player]
        .iter()
        .zip(&solution.nodes[node.index].combos)
        .find(|(h, _)| h.probability > 0. && cards.iter().all(|&c| h.combo.holds(c)))
    else {
        report.hand = Err("These cards have no compatible deals on this line in the new solve.");
        return Ok(report);
    };
    let before = original
        .distribution(index)?
        .ok_or("The original line is unavailable.")?;
    report.opponents = swings([&before, &after], cards)?;
    let ev = columns
        .iter()
        .map(|&i| row.ev[i].filter(|v| v.is_finite()))
        .collect::<Option<Vec<_>>>();
    report.hand = ev
        .map(|ev| Hand {
            cards,
            ev,
            frequency: columns.iter().map(|&i| row.strategy[i]).collect(),
            deal_share: marginal.probability,
            weight: row.reach,
        })
        .ok_or("The line is live but this hand has no reliable action values in the new solve.");
    Ok(report)
}

fn swings(deals: [&Distribution<'_>; 2], cards: [Card; 2]) -> Result<Vec<Swing>, String> {
    let mut shares = BTreeMap::new();
    for (side, dist) in deals.iter().enumerate() {
        let mass: f64 = odds::compatible(dist, cards).map(|h| h.reach).sum();
        if mass <= 0. || !mass.is_finite() {
            return Err("No compatible opponent hands at this decision.".into());
        }
        for h in odds::compatible(dist, cards) {
            let mut pair = h.combo.cards;
            pair.sort_unstable();
            shares.entry(pair).or_insert([0.; 2])[side] = h.reach / mass;
        }
    }
    let mut rows: Vec<_> = shares.into_iter().collect();
    let change = |[a, b]: [f64; 2]| (b - a).abs();
    rows.sort_by(|a, b| change(b.1).total_cmp(&change(a.1)));
    rows.truncate(5);
    Ok(rows)
}
