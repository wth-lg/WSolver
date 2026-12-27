use super::{results::Comparison, study::StudyDraft};
use chop_solver::{cards::parse_board, solve::NodeReport};
use eframe::egui::Context;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
};
use wsolver::{
    DEMO, Spot, Stop, from_json,
    river::{Rake, RakedOutcome, RakedProgress, Schedule, Trainer},
};

#[derive(Clone)]
pub(super) struct Draft {
    pub board: String,
    pub oop: String,
    pub ip: String,
    pub pot: String,
    pub stack: String,
    pub bets: [String; 2],
    pub options: Options,
    pub schedule: Schedule,
}

#[derive(Clone)]
pub(super) struct Options {
    pub rate: String,
    pub cap: String,
    pub rounds: String,
    pub target: String,
}

impl Default for Draft {
    fn default() -> Self {
        let spot: Spot = from_json(DEMO.as_bytes()).expect("built-in river example");
        Self {
            board: spot.board,
            oop: spot.oop_range,
            ip: spot.ip_range,
            pot: spot.pot.to_string(),
            stack: spot.stack.to_string(),
            bets: ["100".into(), String::new()],
            options: Options::new(spot.max_iterations, spot.target_exploitability.to_string()),
            schedule: Schedule::Stock,
        }
    }
}

pub(super) struct Run {
    pub score: RakedProgress,
    pub stop: Stop,
    pub nodes: Vec<NodeReport>,
}

pub(super) enum Request {
    Quick(Box<Draft>),
    Study(Box<StudyDraft>),
}

pub(super) struct Job {
    pub cancel: Arc<AtomicBool>,
    pub reply: Receiver<Result<Comparison, String>>,
    pub latest: Arc<Mutex<Option<(&'static str, RakedProgress)>>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Job {
    pub fn start(ctx: Context, request: Request) -> Result<Self, String> {
        let (tx, reply) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(Mutex::new(None));
        let job = Self {
            cancel: cancel.clone(),
            reply,
            latest: latest.clone(),
        };
        thread::Builder::new()
            .spawn(move || {
                // Keep one measurement even if Tools is off screen for the whole solve.
                let notify = |phase, p| *latest.lock().unwrap() = Some((phase, p));
                let result = match request {
                    Request::Quick(draft) => draft.compare(&cancel, notify),
                    Request::Study(draft) => draft.compare(&cancel, notify),
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(job)
    }
}

fn number(text: &str, field: &str) -> Result<f32, String> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("Enter a number for {field}."))
}

fn sizes(text: &str, seat: &str) -> Result<Vec<f32>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut sizes = Vec::new();
    for part in text.split(',') {
        let pct = number(part, &format!("{seat} bet size"))?;
        if sizes.len() == 2 || pct < 1. {
            return Err(format!(
                "Use up to two {seat} bets of at least 1% each, like 50,100."
            ));
        }
        sizes.push(pct);
    }
    Ok(sizes)
}

impl Options {
    pub fn new(rounds: u32, target: String) -> Self {
        Self {
            rate: "5".into(),
            cap: "1".into(),
            rounds: rounds.to_string(),
            target,
        }
    }

    pub fn configure(&self, spot: &mut Spot) -> Result<(Rake, String), String> {
        spot.target_exploitability = number(&self.target, "the mean gain target")?;
        if spot.target_exploitability < 0. {
            return Err("Target gain must be zero or more.".into());
        }
        spot.max_iterations = self
            .rounds
            .trim()
            .parse()
            .ok()
            .filter(|n| (1..=100_000).contains(n))
            .ok_or("Choose 1 to 100,000 rounds per run.")?;
        let cap = (!self.cap.trim().is_empty())
            .then(|| number(&self.cap, "rake cap"))
            .transpose()?;
        let rate = number(&self.rate, "rake percentage")?;
        let rake = Rake::new(rate, cap)?;
        let rule = match cap {
            Some(0.) => "No fee  ·  0 bb cap".into(),
            _ if rate == 0. => "No fee  ·  0% rake".into(),
            Some(cap) => format!("{rate}% rake  ·  {cap} bb cap"),
            None => format!("{rate}% rake  ·  No cap"),
        };
        Ok((rake, rule))
    }
}

impl Draft {
    fn compare(
        &self,
        cancel: &AtomicBool,
        notify: impl Fn(&'static str, RakedProgress),
    ) -> Result<Comparison, String> {
        let mut spot: Spot = from_json(DEMO.as_bytes())?;
        spot.lines.clear();
        spot.board = self.board.clone();
        if parse_board(&spot.board)?.len() != 5 {
            return Err("Enter five different river cards, like Kc Td 7h 4s 2c.".into());
        }
        let range = |text: &str| match text.trim() {
            "*" => "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+".to_owned(),
            s => s.to_owned(),
        };
        spot.oop_range = range(&self.oop);
        spot.ip_range = range(&self.ip);
        spot.pot = number(&self.pot, "gross pot")?;
        spot.stack = number(&self.stack, "effective stack")?;
        let mut ip = spot.river.clone();
        ip.bet = sizes(&self.bets[1], "IP")?;
        spot.river_ip = Some(ip);
        spot.river.bet = sizes(&self.bets[0], "OOP")?;
        let (rake, rule) = self.options.configure(&mut spot)?;
        spot.threads = 1;
        spot.max_memory_mb = 64;
        spot.max_seconds = Some(15.);
        let mut trainer = Trainer::new(spot)?;
        // The native tree can merge, omit or turn an oversized bet into a shove.
        let tree = trainer.tree();
        for (line, menu) in [
            (&[][..], &tree.spot().river),
            (&["check"][..], tree.spot().river_ip.as_ref().unwrap()),
        ] {
            let choices = &tree.decision(line)?.choices;
            if choices.len() != menu.bet.len() + 1
                || menu
                    .bet
                    .iter()
                    .zip(&choices[1..])
                    .any(|(pct, c)| c.action.amount != pct / 100. * tree.spot().pot)
            {
                return Err(
                    "Use distinct bet sizes that fit the stack. Leave a box empty for check only."
                        .into(),
                );
            }
        }
        let mut run = |phase, rule| {
            let RakedOutcome::Finished {
                progress,
                stopped,
                nodes,
                ..
            } = trainer.run_raked(rule, self.schedule, cancel, |p| notify(phase, p))?
            else {
                return Err("Cancelled".to_owned());
            };
            if progress.iterations == 0 {
                return Err("Time ran out before the first round. Try narrower ranges.".into());
            }
            Ok(Run {
                score: progress,
                stop: stopped,
                nodes,
            })
        };
        let plain = run("No rake", Rake::default())?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let paid = run("With rake", rake)?;
        Comparison::new([plain, paid], rule)
    }
}
