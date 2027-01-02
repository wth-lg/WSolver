use super::sizes::Output;
use crate::desktop::model::{Setup, Storage, class, class_index};
use chop_solver::{
    cards::{Card, card_name, parse_board},
    tree::Action,
};
use eframe::egui::Context;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};
use wsolver::{
    Spot, Stop,
    navigation::Tree,
    postflop::{Outcome, Progress, Trainer, Trial, sharing::Mode, update::Method},
    reports::sizes,
};

pub(super) struct Draft {
    pub source: &'static str,
    pub spot: Spot,
    pub board: Vec<Card>,
    pub openings: [String; 2],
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
    pub fn paired() -> Self {
        let spot =
            wsolver::from_json(include_bytes!("../../../../../examples/long-river.json")).unwrap();
        Self::new("Paired river", spot).unwrap()
    }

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
        let tree = Tree::new(spot.clone())?;
        Self::from_tree(source, spot, &tree)
    }

    pub(super) fn from_tree(source: &'static str, spot: Spot, tree: &Tree) -> Result<Self, String> {
        let board = parse_board(&spot.board)?;
        Ok(Self {
            source,
            openings: super::sizes::preview(tree, board.len())?,
            rounds: spot.max_iterations.to_string(),
            target: spot.target_exploitability.to_string(),
            memory: spot.max_memory_mb.to_string(),
            board,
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
            .filter(|n| (1..=wsolver::MAX_SOLVE_MIB).contains(n))
            .ok_or_else(|| {
                format!(
                    "Enter a memory limit of 1 to {} MiB.",
                    wsolver::MAX_SOLVE_MIB
                )
            })?;
        Ok(s)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Memory {
    pub mode: Mode,
    pub learned: usize,
    pub physical: Option<usize>,
    pub estimate: usize,
}

#[derive(Default, Clone)]
pub(super) struct Trace {
    pub target: f32,
    pub runs: [Run; 2],
    pub all: Vec<(Method, Run)>,
    pub size_checks: Vec<Option<Progress>>,
}

impl Trace {
    fn run_mut(&mut self, i: usize) -> &mut Run {
        if self.all.is_empty() {
            &mut self.runs[i]
        } else {
            &mut self.all[i].1
        }
    }
}

pub(super) enum Order {
    Single(Method),
    Pair([Trial; 2]),
    All([Method; 9]),
}

#[derive(Default, Clone)]
pub(super) struct Run {
    pub started: Option<Instant>,
    pub memory: Option<Memory>,
    pub checks: usize,
    pub points: Vec<Progress>,
    pub finished: Option<(Duration, Result<Opening, String>)>,
}

#[derive(Clone)]
pub(super) struct Opening {
    pub stop: Stop,
    pub mix: Vec<(Action, f64)>,
    pub rows: Arc<Rows>,
}

pub(super) struct Rows {
    pub live: Vec<(usize, [Card; 2])>,
    stride: usize,
    policy: Vec<f32>,
}

impl Rows {
    pub fn frequency(&self, index: usize, column: usize) -> f64 {
        f64::from(self.policy[column * self.stride + index])
    }
}

fn live_hands(outcome: &Outcome) -> impl Iterator<Item = (usize, [Card; 2])> + '_ {
    let [oop, ip] = outcome.layout.ranges();
    oop.iter()
        .enumerate()
        .filter(move |(_, h)| ip.iter().any(|other| !h.overlaps(other)))
        .map(|(i, h)| (i, h.cards))
}

impl Opening {
    fn from_outcome(outcome: Outcome) -> Self {
        Self {
            stop: outcome.stopped,
            mix: sizes::root_mix(&outcome),
            rows: Arc::new(Rows {
                live: live_hands(&outcome).collect(),
                stride: outcome.layout.ranges()[0].len(),
                policy: outcome.root_policy,
            }),
        }
    }
}

pub(super) struct Report {
    pub outcome: Outcome,
    pub live: Vec<(usize, String, String)>,
}

impl Report {
    fn new(outcome: Outcome) -> Self {
        let live = live_hands(&outcome)
            .map(|(i, cards)| {
                let [a, b] = cards.map(card_name);
                let label = class(class_index(cards));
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
    Methods,
    Sizes(Output),
}

pub(super) struct Job<R = Reply> {
    pub started: Instant,
    pub trace: Arc<Mutex<Trace>>,
    cancel: Arc<AtomicBool>,
    reply: Receiver<Result<R, String>>,
}

impl<R> Drop for Job<R> {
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
            let tree = input
                .study_tree()
                .map_err(|e| format!("Study not copied. {e}"))?;
            Draft::from_tree(source, tree.spot().clone(), &tree).map(Reply::Copy)
        })
    }

    pub fn solve(ctx: Context, spot: Spot, order: Order, share: bool) -> Result<Self, String> {
        if let Order::Pair(pair) = &order
            && pair
                .iter()
                .any(|rule| rule.first_average() > spot.max_iterations)
        {
            let first = Trial::Wop.first_average();
            return Err(format!(
                "Set Max rounds to at least {first}. WOP-CFR begins averaging after {} rounds.",
                first - 1
            ));
        }
        Self::start(ctx.clone(), move |cancel, trace| {
            {
                let mut trace = trace.lock().unwrap();
                trace.target = spot.target_exploitability;
                if let Order::All(list) = &order {
                    trace.all = list
                        .iter()
                        .map(|&method| (method, Run::default()))
                        .collect();
                }
            }
            let train = |i: usize, input, method: Trial| -> Result<Outcome, String> {
                let trainer = if share {
                    Trainer::with_suit_sharing(input, cancel)
                } else {
                    Trainer::new(input, cancel)
                }?;
                let estimate = method.estimated_bytes(&trainer);
                let forecast = estimate - trainer.estimated_bytes();
                let mut memory = Memory {
                    mode: trainer.storage_mode(),
                    learned: trainer.payload_bytes() + forecast,
                    physical: None,
                    estimate,
                };
                trace.lock().unwrap().run_mut(i).memory = Some(memory);
                // Keep the first and latest checkpoints as the chart thins out.
                let mut stride = 10;
                let first = method.first_average();
                let outcome = method.run(trainer, cancel, |p| {
                    let mut trace = trace.lock().unwrap();
                    let run = trace.run_mut(i);
                    run.checks += 1;
                    let points = &mut run.points;
                    let sample =
                        |p: &Progress| p.iterations == first || p.iterations.is_multiple_of(stride);
                    if points.last().is_some_and(|last| !sample(last)) {
                        points.pop();
                    }
                    if points.len() == 128 {
                        stride *= 2;
                        points.retain(|p| {
                            p.iterations == first || p.iterations.is_multiple_of(stride)
                        });
                    }
                    points.push(p);
                })?;
                let physical = outcome.layout.estimate().payload_bytes;
                memory.physical = Some(if method.predicts() {
                    physical + physical / 2
                } else {
                    physical
                });
                trace.lock().unwrap().run_mut(i).memory = Some(memory);
                Ok(outcome)
            };
            let all;
            let methods: &[Trial] = match &order {
                Order::Single(method) => {
                    return train(0, spot, (*method).into())
                        .map(Report::new)
                        .map(Reply::Solved);
                }
                Order::Pair(list) => list,
                Order::All(list) => {
                    all = list.map(Trial::from);
                    &all
                }
            };
            for (i, &method) in methods.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Cancelled. No results kept.".into());
                }
                let input = spot.clone();
                trace.lock().unwrap().run_mut(i).started = Some(Instant::now());
                ctx.request_repaint();
                let start = Instant::now();
                let result = train(i, input, method);
                let elapsed = start.elapsed();
                let opening = result.map(Opening::from_outcome);
                trace.lock().unwrap().run_mut(i).finished = Some((elapsed, opening));
            }
            Ok(Reply::Methods)
        })
    }

    pub fn compare(
        ctx: Context,
        spot: Spot,
        seat: sizes::Seat,
        percentages: Vec<f32>,
        options: sizes::Options<Method>,
    ) -> Result<Self, String> {
        Self::start(ctx, move |cancel, trace| {
            // One latest checkpoint per request, including the current menu.
            trace.lock().unwrap().size_checks = vec![None; percentages.len() + 1];
            sizes::compare(&spot, seat, &percentages, options, cancel, |i, p| {
                trace.lock().unwrap().size_checks[i] = Some(p);
            })
            .map(|report| Reply::Sizes(Output::Comparison(report)))
        })
    }

    pub fn simplify(
        ctx: Context,
        spot: Spot,
        seat: sizes::Seat,
        loss: f64,
        options: sizes::Options<Method>,
    ) -> Result<Self, String> {
        Self::start(ctx, move |cancel, trace| {
            sizes::simplify(&spot, seat, loss, options, cancel, |i, p| {
                let mut trace = trace.lock().unwrap();
                trace.size_checks.resize(i + 1, None);
                trace.size_checks[i] = Some(p);
            })
            .map(|report| Reply::Sizes(Output::Advice(report)))
        })
    }
}

impl<R> Job<R> {
    pub(super) fn start(
        ctx: Context,
        work: impl FnOnce(&AtomicBool, &Mutex<Trace>) -> Result<R, String> + Send + 'static,
    ) -> Result<Self, String>
    where
        R: Send + 'static,
    {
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

    pub fn poll(&self) -> Option<Result<R, String>> {
        Some(match self.reply.try_recv() {
            Err(TryRecvError::Empty) => return None,
            _ if self.stopping() => Err("Cancelled. No results kept.".into()),
            Err(TryRecvError::Disconnected) => Err("The solver stopped unexpectedly.".into()),
            Ok(reply) => reply,
        })
    }
}
