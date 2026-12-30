//! One coordinator sizes decisions in input order. Private solve pools can
//! train independently. Only the coordinator records results and progress.
use super::{Decision, Parallel, Request, Status, grade};
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::mpsc,
    thread,
    time::Instant,
};

pub(super) struct Entry<'a> {
    pub request: &'a Request,
    pub decision: Option<&'a Decision>,
    pub status: Option<Status>,
}

struct Completed {
    index: usize,
    workers: usize,
    mib: f64,
    status: Status,
}

#[derive(Default)]
struct Active {
    jobs: usize,
    workers: usize,
    mib: f64,
}

impl Active {
    fn start(&mut self, workers: usize, mib: f64, peak: &mut Parallel) {
        self.jobs += 1;
        self.workers += workers;
        self.mib += mib;
        peak.peak_jobs = peak.peak_jobs.max(self.jobs);
        peak.peak_workers = peak.peak_workers.max(self.workers);
        peak.peak_estimated_mib = peak.peak_estimated_mib.max(self.mib);
    }

    fn record(&mut self, entries: &mut [Entry], result: Completed) {
        self.jobs -= 1;
        self.workers -= result.workers;
        self.mib -= result.mib;
        entries[result.index].status = Some(result.status);
    }
}

pub(super) fn run(
    entries: &mut [Entry],
    jobs: usize,
    deadline: Instant,
    mut cancel: impl FnMut(usize) -> bool,
) -> Parallel {
    let mut peak = Parallel {
        requested_jobs: jobs,
        ..Parallel::default()
    };
    let mut active = Active::default();
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        for i in 0..entries.len() {
            for result in rx.try_iter() {
                active.record(entries, result);
            }
            if cancel(i - active.jobs) {
                break;
            }
            if entries[i].status.is_some() {
                continue;
            }
            let decision = entries[i].decision.expect("eligible entry has a decision");
            let request = entries[i].request;
            let limits = request.assumptions.limits();
            let workers = limits.threads;
            // Invalid worker counts are rejected by prepare without a pool.
            while active.jobs == jobs || (workers <= 8 && active.workers + workers > 8) {
                active.record(entries, rx.recv().unwrap());
            }
            if jobs > 1 && cancel(i - active.jobs) {
                break;
            }
            if Instant::now() >= deadline {
                entries[i].status = Some(Status::BudgetExhausted);
                continue;
            }
            let plan = match grade::prepare(decision, request, &limits, deadline) {
                Ok(plan) => plan,
                Err(status) => {
                    entries[i].status = Some(status);
                    continue;
                }
            };
            // A tree too large to pair still runs on its own. Preflight has
            // already rejected any tree too large for the entire budget.
            let mib = plan.estimate().total_mb;
            for result in rx.try_iter() {
                active.record(entries, result);
            }
            while active.mib + mib > 1024. {
                active.record(entries, rx.recv().unwrap());
            }
            if jobs > 1 && cancel(i - active.jobs) {
                break;
            }
            let solve = move || grade::run(plan, decision, &limits, deadline);
            let complete = move |status| Completed {
                index: i,
                workers,
                mib,
                status,
            };
            active.start(workers, mib, &mut peak);
            if jobs == 1 {
                active.record(entries, complete(solve()));
                continue;
            }
            let sender = tx.clone();
            // Always report completion, including a worker failure. Otherwise
            // the coordinator could wait forever for the reserved capacity.
            const FAILED: Status = Status::Failed {
                reason: "session worker unavailable",
            };
            let start = thread::Builder::new().spawn_scoped(scope, move || {
                let status = catch_unwind(AssertUnwindSafe(solve)).unwrap_or(FAILED);
                let _ = sender.send(complete(status));
            });
            if start.is_err() {
                active.record(entries, complete(FAILED));
            }
        }
        drop(tx);
        for result in rx {
            active.record(entries, result);
        }
    });
    peak
}
