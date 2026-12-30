//! Cache small hand reports only while this comparison is open.
mod choose;
mod pair;
mod view;

use super::*;
use history::analysis::later::{Choice, Input, Report, choices};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::postflop::{ContinuationAction, Trial};

type Answer = Result<Report, String>;

struct Slot {
    method: Choice,
    answer: Option<Answer>,
}

#[derive(Default)]
pub(super) struct Comparison {
    job: Option<(Arc<AtomicBool>, Receiver<Answer>)>,
    slots: Vec<Slot>,
    active: usize,
    choosing: bool,
    first: Option<usize>,
    best_later: bool,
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
        self.first = None;
        self.slots.clear();
        self.choosing = false;
    }

    pub fn start(&mut self, ctx: &Context, grade: &Analysis) {
        self.slots = choices()
            .map(|method| Slot {
                method,
                answer: None,
            })
            .collect();
        self.load(ctx, grade, 0);
    }

    fn load(&mut self, ctx: &Context, grade: &Analysis, index: usize) {
        self.choosing = false;
        self.active = index;
        let slot = &mut self.slots[index];
        ctx.request_discard("Open hand prices");
        if matches!(slot.answer, Some(Ok(_))) {
            return;
        }
        slot.answer = None;
        let trial = slot.method.trial;
        let input = Input::from_grade(grade);
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.job = Some((cancel.clone(), rx));
        let ctx = ctx.clone();
        thread::spawn(move || {
            let answer = input.and_then(|i| i.run(trial, &cancel));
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
            self.slots[self.active].answer = Some(answer);
        }
        self.job = None;
    }
}
