//! One independent Compact measurement owned by the current individual grade.
mod view;

use super::*;
use history::analysis::later::{Input, Report};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::postflop::{ContinuationAction, Trial, update::Schedule};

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

    pub fn start(&mut self, ctx: &Context, grade: &Analysis) {
        let input = Input::from_grade(grade);
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.job = Some((cancel.clone(), rx));
        ctx.request_discard("Compare later play");
        let ctx = ctx.clone();
        thread::spawn(move || {
            let answer = input.and_then(|i| i.run(Trial::Regular(Schedule::Stock.into()), &cancel));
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
