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
    postflop::{Outcome, Progress, Trainer, sharing::Mode, update::Schedule},
    reports::sizes,
};

pub(super) struct Draft {
    pub source: &'static str,
    pub spot: Spot,
    pub board: Vec<Card>,
    pub rounds: String,
    pub target: String,
    pub memory: String,
}

impl Default for Draft {
    fn default() -> Self {
        let spot = wsolver::from_json(wsolver::DEMO.as_bytes()).unwrap();
        Self::new("River bluff", spot).unwrap()
    }
}

impl Draft {
    pub fn flop() -> Self {
        let spot = wsolver::from_json(include_bytes!("../../../../../examples/flop.json")).unwrap();
        Self::new("Flop shove", spot).unwrap()
    }

    pub fn suited() -> Self {
        // Same teaching spot as examples/shared_solve.rs.
        let mut spot = Self::flop().spot;
        spot.board = "Qs 9s 4s".into();
        spot.oop_range = "AA:0.5,JTs".into();
        spot.ip_range = "KQs,KK".into();
        spot.river.bet.push(50.);
        spot.turn = Some(spot.river.clone());
        Self::new("Suited flop", spot).unwrap()
    }

    pub(super) fn new(source: &'static str, spot: Spot) -> Result<Self, String> {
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

#[derive(Clone, Copy)]
pub(super) struct Memory {
    pub mode: Mode,
    pub learned: usize,
    pub estimate: usize,
}

#[derive(Default, Clone)]
pub(super) struct Trace {
    pub memory: Option<Memory>,
    pub target: f32,
    pub points: Vec<Progress>,
    pub size_checks: Vec<Option<Progress>>,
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
    Compared(sizes::Report),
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

    pub fn solve(
        ctx: Context,
        spot: Spot,
        schedule: Schedule,
        share: bool,
    ) -> Result<Self, String> {
        Self::start(ctx, move |cancel, trace| {
            trace.lock().unwrap().target = spot.target_exploitability;
            let trainer = if share {
                Trainer::with_suit_sharing(spot, cancel)
            } else {
                Trainer::new(spot, cancel)
            }?;
            trace.lock().unwrap().memory = Some(Memory {
                mode: trainer.storage_mode(),
                learned: trainer.payload_bytes(),
                estimate: trainer.estimated_bytes(),
            });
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

    pub fn compare(
        ctx: Context,
        spot: Spot,
        seat: sizes::Seat,
        percentages: Vec<f32>,
        options: sizes::Options,
    ) -> Result<Self, String> {
        Self::start(ctx, move |cancel, trace| {
            // One latest checkpoint per request, including the current menu.
            trace.lock().unwrap().size_checks = vec![None; percentages.len() + 1];
            sizes::compare(&spot, seat, &percentages, options, cancel, |i, p| {
                trace.lock().unwrap().size_checks[i] = Some(p);
            })
            .map(Reply::Compared)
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
