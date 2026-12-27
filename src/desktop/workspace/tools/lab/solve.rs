use crate::desktop::model::{Setup, Storage, class, class_index};
use chop_solver::cards::{Card, card_name, parse_board};
use eframe::egui::Context;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Instant,
};
use wsolver::{
    Spot,
    postflop::{Outcome, Progress, Trainer, update::Schedule},
};

pub(super) struct Draft {
    pub source: &'static str,
    pub spot: Spot,
    pub board: Vec<Card>,
    pub rounds: String,
    pub target: String,
    pub memory: String,
}

impl Draft {
    pub fn example(flop: bool) -> Self {
        let (source, json) = if flop {
            (
                "Flop shove",
                include_str!("../../../../../examples/flop.json"),
            )
        } else {
            ("River bluff", wsolver::DEMO)
        };
        Self::new(source, wsolver::from_json(json.as_bytes()).unwrap()).unwrap()
    }

    fn new(source: &'static str, spot: Spot) -> Result<Self, String> {
        Ok(Self {
            source,
            rounds: spot.max_iterations.to_string(),
            target: spot.target_exploitability.to_string(),
            memory: spot.max_memory_mb.to_string(),
            board: parse_board(&spot.board)?,
            spot,
        })
    }

    pub fn configured(&self) -> Result<Spot, String> {
        let mut s = self.spot.clone();
        s.max_iterations = self
            .rounds
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=100_000).contains(n))
            .ok_or("Enter 1 to 100,000 whole rounds.")?;
        s.target_exploitability = self
            .target
            .trim()
            .parse()
            .ok()
            .filter(|n: &f32| n.is_finite() && *n > 0.)
            .ok_or("Enter a positive target gap in percent of the pot.")?;
        s.max_memory_mb = self
            .memory
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=1536).contains(n))
            .ok_or("Enter a memory limit of 1 to 1,536 MiB.")?;
        Ok(s)
    }
}

#[derive(Default, Clone)]
pub(super) struct Trace {
    pub bytes: Option<usize>,
    pub target: f32,
    pub points: Vec<Progress>,
}

pub(super) struct Report {
    pub outcome: Outcome,
    pub live: Vec<(usize, String, String)>,
}

impl Report {
    fn new(outcome: Outcome) -> Self {
        let [oop, ip] = outcome.layout.ranges();
        let live = oop
            .iter()
            .enumerate()
            .filter(|(_, h)| ip.iter().any(|other| !h.overlaps(other)))
            .map(|(i, h)| {
                let [a, b] = h.cards.map(card_name);
                let label = class(class_index(h.cards));
                let keys = format!("{a}{b} {b}{a} {label}").to_ascii_lowercase();
                (i, format!("{a}{b}"), keys)
            })
            .collect();
        Self { outcome, live }
    }
}

pub(super) enum Reply {
    Copy(Draft),
    Solved(Report),
}

pub(super) struct Job {
    pub started: Instant,
    pub trace: Arc<Mutex<Trace>>,
    cancel: Arc<AtomicBool>,
    reply: Receiver<Result<Reply, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Job {
    pub fn copy(ctx: Context, setup: &Setup) -> Result<Self, String> {
        setup.check_size()?;
        let input = setup.clone();
        Self::start(ctx, move |_, _| {
            if input.limits.storage == Storage::I16 {
                return Err("Study not copied. Choose f32 storage in Study and copy again.".into());
            }
            let source = if input.line.is_empty() {
                "Study copy"
            } else {
                "Study copy · line ignored"
            };
            let tree = input.tree().map_err(|e| format!("Study not copied. {e}"))?;
            Draft::new(source, tree.spot().clone()).map(Reply::Copy)
        })
    }

    pub fn solve(ctx: Context, spot: Spot, schedule: Schedule) -> Result<Self, String> {
        Self::start(ctx, move |cancel, trace| {
            trace.lock().unwrap().target = spot.target_exploitability;
            let trainer = Trainer::new(spot, cancel)?;
            trace.lock().unwrap().bytes = Some(trainer.estimated_bytes());
            // Keep the first and latest checkpoints as the chart thins out.
            let mut stride = 10;
            let result = trainer.run(schedule, cancel, |p| {
                let mut trace = trace.lock().unwrap();
                let points = &mut trace.points;
                let sample =
                    |p: &Progress| p.iterations == 1 || p.iterations.is_multiple_of(stride);
                if points.last().is_some_and(|last| !sample(last)) {
                    points.pop();
                }
                if points.len() == 128 {
                    stride *= 2;
                    points.retain(|p| p.iterations == 1 || p.iterations.is_multiple_of(stride));
                }
                points.push(p);
            })?;
            Ok(Reply::Solved(Report::new(result)))
        })
    }

    fn start(
        ctx: Context,
        work: impl FnOnce(&AtomicBool, &Mutex<Trace>) -> Result<Reply, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, reply) = mpsc::sync_channel(1);
        let cancel = Arc::<AtomicBool>::default();
        let trace = Arc::<Mutex<Trace>>::default();
        let job = Self {
            started: Instant::now(),
            trace: trace.clone(),
            cancel: cancel.clone(),
            reply,
        };
        thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(work(&cancel, &trace));
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(job)
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
    pub fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn poll(&self) -> Option<Result<Reply, String>> {
        Some(match self.reply.try_recv() {
            Err(TryRecvError::Empty) => return None,
            _ if self.stopping() => Err("Cancelled. No results kept.".into()),
            Err(TryRecvError::Disconnected) => Err("The solver stopped unexpectedly.".into()),
            Ok(reply) => reply,
        })
    }
}
