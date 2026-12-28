//! Prepare exactly the game that Start training will consume.
use super::{Draft, Settings, Worker};
use std::sync::atomic::AtomicBool;
use wsolver::three::{Game, TrainQuote};

pub(super) struct Plan {
    pub game: Game,
    pub workers: usize,
    quote: TrainQuote,
}

impl Plan {
    pub fn summary(&self) -> String {
        let mut work = self.quote.work.to_string();
        for i in (1..work.len()).rev().skip(2).step_by(3) {
            work.insert(i, ',');
        }
        format!(
            "{}   ·   {:.2} MiB of 128 MiB   ·   {work} work units",
            count(self.workers),
            self.quote.bytes as f64 / 1_048_576.
        )
    }

    fn new(draft: Draft, settings: Settings, stop: &AtomicBool) -> Result<Self, String> {
        let (spot, _) = draft.setup()?;
        let game = Game::new(&spot, stop)?;
        let workers = if settings.single || game.quote().combos.iter().any(|&n| n < 4) {
            1
        } else {
            std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
        };
        let quote = game.training_quote_with_workers(settings.rounds, workers)?;
        Ok(Self {
            game,
            workers,
            quote,
        })
    }
}

pub(super) fn count(n: usize) -> String {
    format!("{n} worker{}", if n == 1 { "" } else { "s" })
}

#[derive(Default)]
pub(super) struct Preview {
    job: Option<Worker<Plan>>,
    pub result: Option<Result<Plan, String>>,
    pub focus_start: bool,
}

impl Preview {
    pub fn clear(&mut self) {
        self.result = None;
        self.focus_start = false;
        if let Some(job) = &self.job {
            job.cancel();
        }
    }

    pub fn update(&mut self, draft: &Draft, settings: Settings) {
        if self.result.is_some() {
            return;
        }
        // Keep the slot until a cancelled check exits. Poll discards its reply.
        if let Some(result) = Worker::poll(&mut self.job) {
            self.result = Some(result);
        } else if self.job.is_none() {
            let draft = draft.clone();
            match Worker::start(move |stop| Plan::new(draft, settings, stop)) {
                Ok(job) => self.job = Some(job),
                Err(e) => self.result = Some(Err(e)),
            }
        }
    }
}
