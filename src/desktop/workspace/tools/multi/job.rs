use super::{Measurement, Solution, Study, impact};
use eframe::egui::Context;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

pub(super) struct Job<T> {
    cancel: Arc<AtomicBool>,
    progress: Arc<Mutex<Option<Measurement>>>,
    answer: Receiver<Result<T, String>>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Job<T> {
    pub fn start(
        ctx: Context,
        work: impl FnOnce(&AtomicBool, &mut (dyn FnMut(Measurement) + Send)) -> Result<T, String>
        + Send
        + 'static,
    ) -> Result<Self, String> {
        let (tx, answer) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(Mutex::new(None));
        let (stop, latest) = (cancel.clone(), progress.clone());
        std::thread::Builder::new()
            .name("Three-way study".into())
            .spawn(move || {
                let result = work(&stop, &mut |m| {
                    *latest.lock().unwrap() = Some(m);
                    ctx.request_repaint();
                });
                let _ = tx.send(result);
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            cancel,
            progress,
            answer,
        })
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn progress(&self) -> Option<Measurement> {
        *self.progress.lock().unwrap()
    }

    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.answer.try_recv() {
            Err(TryRecvError::Empty) => None,
            _ if self.stopping() => Some(Err("Stopped. Your setup is still here.".into())),
            Err(TryRecvError::Disconnected) => Some(Err("The solver stopped unexpectedly.".into())),
            Ok(value) => Some(value),
        }
    }
}

pub(super) struct Solved {
    pub solution: Arc<Solution>,
    /// Additional value of freeing each replying player against the same opponents.
    pub extra_bb: Option<[f64; 3]>,
    pub moves: Option<impact::Point>,
}

pub(super) fn solve(
    ctx: Context,
    study: Study,
    query: Option<impact::Query>,
) -> Result<Job<Solved>, String> {
    Job::start(ctx, move |stop, progress| {
        let p = study.prepare_auto(stop)?;
        let solution = p.layout.solve_auto(p.options, stop, progress)?;
        let extra_bb = if solution.profile.game().locks().is_empty() {
            None
        } else {
            let free = solution.profile.evaluate_unlocked_with_workers(
                solution.workers,
                study.memory_mib,
                stop,
            )?;
            Some(std::array::from_fn(|i| {
                let allowed = solution.kept.values[i].best_response;
                ((free[i].best_response - allowed) / 100.).max(0.)
            }))
        };
        let moves = query.map(|q| q.after(&solution, stop)).transpose()?;
        Ok(Solved {
            moves,
            solution: Arc::new(solution),
            extra_bb,
        })
    })
}
