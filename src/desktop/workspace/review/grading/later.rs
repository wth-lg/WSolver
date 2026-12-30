//! Cache small hand reports only while this comparison is open.
mod choose;
mod pair;
mod view;

use super::*;
use history::analysis::later::{Choice, Input, Report, TIGHT_TARGET, choices};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::postflop::{ContinuationAction, Trial};

type Answer = Result<Report, String>;

struct Slot {
    method: Choice,
    answers: [Option<Answer>; 2],
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Goal {
    #[default]
    Original,
    Tight,
}

impl Goal {
    fn other(self) -> Self {
        match self {
            Self::Original => Self::Tight,
            Self::Tight => Self::Original,
        }
    }

    fn percent(self, grade: &Analysis) -> f64 {
        match self {
            Self::Original => grade.spot["target_exploitability"]
                .as_f64()
                .expect("graded target"),
            Self::Tight => TIGHT_TARGET,
        }
    }
}

impl Slot {
    fn answer(&self, goal: Goal) -> Option<&Answer> {
        self.answers[goal as usize].as_ref()
    }
}

#[derive(Default)]
pub(super) struct Comparison {
    job: Option<(Arc<AtomicBool>, Receiver<Answer>)>,
    slots: Vec<Slot>,
    active: usize,
    choosing: bool,
    first: Option<usize>,
    best_later: bool,
    goal: Goal,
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
        self.goal = Goal::Original;
        self.slots = choices()
            .map(|method| Slot {
                method,
                answers: [None, None],
            })
            .collect();
        self.load(ctx, grade, 0);
    }

    fn load(&mut self, ctx: &Context, grade: &Analysis, index: usize) {
        self.choosing = false;
        self.active = index;
        let slot = &mut self.slots[index];
        ctx.request_discard("Open hand prices");
        if matches!(slot.answer(self.goal), Some(Ok(_))) {
            return;
        }
        slot.answers[self.goal as usize] = None;
        let trial = slot.method.trial;
        let input = Input::from_grade(grade);
        let input = match self.goal {
            Goal::Original => input,
            Goal::Tight => input.and_then(Input::tighter),
        };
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
            self.slots[self.active].answers[self.goal as usize] = Some(answer);
        }
        self.job = None;
    }
}
