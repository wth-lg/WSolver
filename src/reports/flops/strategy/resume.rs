//! Pause a comparison between physical flops. Each attempted board starts from
//! scratch. Checkpoints hold measured policies, never a partially trained solver.
//!
//! Run off the UI thread. Keep the exact inputs and a single writer per private
//! project. Limit reads to [archive::MAX_BYTES] plus one byte and reject excess.
//! Never accept imported bytes. The checksum detects accidental damage only.
//! In the callback sync a private temporary file and atomically publish it before
//! returning. A crash can lose work since the last successful publication.
//! On a save error, publish [Session::cache] again before continuing. Persist
//! that same slice on cancellation to include time spent on interrupted work.
//!
//! ```
//! use wsolver::reports::flops::strategy::{Engine, resume::{Session, Pass, End}};
//! # fn example() -> Result<(), String> {
//! let spot = wsolver::from_json(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),
//!     "/examples/flop.json")))?;
//! let picks = [[0, 5, 10], [0, 31, 34]];
//! let stop = false.into();
//! let open = |saved: Option<&[u8]>| Session::open(&spot, &picks, Engine::Native,
//!     60., Default::default(), saved, &stop);
//! let mut job = open(None)?;
//! let mut saved = Vec::new();
//! let end = job.run(Pass::Pending, &stop, |_, bytes| {
//!     saved = bytes.to_vec(); // stand-in for durable publication
//!     Ok(false) // pause here
//! });
//! assert_eq!(end, End::Paused);
//! drop(job);
//! let mut job = open(Some(&saved))?;
//! let end = job.run(Pass::Pending, &stop, |attempt, bytes| {
//!     assert_eq!(attempt.index, 1);
//!     saved = bytes.to_vec();
//!     Ok(true)
//! });
//! assert_eq!(end, End::Finished);
//! let set = job.project(&stop)?;
//! assert_eq!(set.batch().runs.len(), 2);
//! # Ok(()) }
//! # example().unwrap();
//! ```

use super::{
    Card, Engine, Flop, Solved, Spot, Status, Stop,
    archive::{self, Checkpoint, Limits},
    drill,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

/// Eligibility depends on the whole-board measurement, never on whether
/// a specific hand or line was reached, graded or retained for practice.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Blocked,
    /// No completed attempt. WFCP represents both unstarted and interrupted
    /// slots by [Status::Cancelled] in the projected reports.
    Pending,
    Qualified,
    Provisional {
        stopped: Stop,
        gap_pct: f64,
    },
    Expired,
    Failed(String),
}

impl State {
    pub(super) fn of(outcome: &Result<Solved, Status>) -> Self {
        match outcome {
            Ok(policy) => {
                let result = policy.solution();
                if result.stopped == Stop::Target {
                    Self::Qualified
                } else {
                    Self::Provisional {
                        stopped: result.stopped,
                        gap_pct: result.exploitability_pct,
                    }
                }
            }
            Err(Status::Cancelled) => Self::Pending,
            Err(Status::Blocked) => Self::Blocked,
            Err(Status::Expired) => Self::Expired,
            Err(Status::Failed(message)) => Self::Failed(message.clone()),
            Err(_) => unreachable!("line projections are not board outcomes"),
        }
    }

    fn eligible(&self, pass: Pass) -> bool {
        match self {
            Self::Blocked | Self::Qualified => false,
            Self::Pending => pass == Pass::Pending,
            Self::Provisional { .. } | Self::Expired | Self::Failed(_) => pass == Pass::Retry,
        }
    }

    fn improves(&self, prior: &Self) -> bool {
        match (self, prior) {
            (Self::Pending, _) => false,
            (Self::Qualified, _) => true,
            (Self::Provisional { gap_pct, .. }, Self::Provisional { gap_pct: old, .. }) => {
                gap_pct < old
            }
            (_, Self::Provisional { .. }) => false,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    /// Continue cancelled or unstarted slots only.
    Pending,
    /// Retry misses, errors and expirations once each, without filling pending slots.
    Retry,
}

#[derive(Debug)]
pub struct Attempt {
    /// Zero-based position in the original selection.
    pub index: usize,
    pub cards: [Card; 3],
    pub outcome: State,
    /// False when the previous measurement was at least as good.
    pub replaced: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum End {
    /// No more eligible slots in this pass. Inspect [Session::states] for misses.
    Finished,
    Paused,
    Cancelled,
    Deadline,
    /// Encoding or validating a replacement failed. The session becomes
    /// read-only at the previous checkpoint. No callback for this attempt.
    CacheFailed(String),
    /// The new checkpoint remains available through [Session::cache].
    SaveFailed(String),
}

pub(super) struct Plan<'a> {
    pub template: &'a Spot,
    pub engine: Engine,
    pub budget: f64,
    pub limits: Limits,
    pub flops: Vec<Flop>,
}

/// At most [super::MAX_BOARDS] picks. Allow two bounded cache buffers during
/// replacement, one temporary snapshot, and normal solver or restore scratch.
/// The input slice can be released after opening. Projection adds the ordinary
/// comparison and drill budgets.
pub struct Session<'a> {
    plan: Plan<'a>,
    checkpoint: Checkpoint,
    read_only: bool,
}

impl<'a> Session<'a> {
    /// Use None only for a new comparison. Validate all saved records before
    /// training. Report and effective drill budgets must match exactly. The
    /// cache byte limit is a local ceiling applied to both input and output.
    pub fn open(
        template: &'a Spot,
        boards: &[[Card; 3]],
        engine: Engine,
        max_seconds: f64,
        limits: Limits,
        previous: Option<&[u8]>,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let start = Instant::now();
        archive::check_cancel(cancel)?;
        let picks = super::selection(boards)?;
        super::validate(template, &[], max_seconds).map_err(archive::bounded_error)?;
        if matches!(engine, Engine::Compact { .. })
            && template.storage != chop_solver::cells::Storage::F32
        {
            return Err("Choose f32 storage for Compact comparisons.".into());
        }
        let catalog = super::super::calculate(
            [&template.oop_range, &template.ip_range],
            template.threads,
            cancel,
        )?
        .ok_or("Flop count cancelled.")?;
        let flops = picks
            .iter()
            .map(|cards| {
                catalog
                    .boards
                    .iter()
                    .find(|f| f.cards == *cards)
                    .cloned()
                    .ok_or("Unknown flop.")
            })
            .collect::<Result<_, _>>()?;
        let plan = Plan {
            template,
            flops,
            engine,
            budget: max_seconds,
            limits,
        };
        let checkpoint =
            Checkpoint::open(&plan, previous, cancel, start).map_err(archive::bounded_error)?;
        Ok(Self {
            plan,
            checkpoint,
            read_only: false,
        })
    }

    /// Seconds left on the original report clock at this checkpoint.
    pub fn remaining_seconds(&self) -> f64 {
        (self.plan.budget - self.checkpoint.seconds).max(0.)
    }

    /// In pick order, including blockers and all unfinished slots.
    pub fn states(&self) -> &[State] {
        &self.checkpoint.states
    }

    /// The latest valid WFCP checkpoint, including a board awaiting publication after [End::SaveFailed].
    pub fn cache(&self) -> &[u8] {
        &self.checkpoint.bytes
    }

    /// Project all lines and practice rows in original order without solving.
    pub fn project(&self, cancel: &AtomicBool) -> Result<drill::Set, String> {
        let picks: Vec<_> = self.plan.flops.iter().map(|f| f.cards).collect();
        archive::restore(
            self.plan.template,
            &picks,
            self.plan.engine,
            self.cache(),
            cancel,
        )
    }

    /// Visit each eligible slot once. Return Ok(false) after saving to pause.
    /// Native finishes an active solve. Compact can interrupt before measuring.
    /// The original shared clock charges initial preparation, attempts (including
    /// retries) and encoding. Reopening, projection, callback and idle time are
    /// excluded. An exhausted clock cannot be extended. A retry that cannot fit
    /// the original sequence of deadlines returns [End::CacheFailed]. Leave
    /// room in the shared budget for full per-board limits when planning retries.
    /// The smaller measured gap wins between provisional results. Equal gaps
    /// and unmeasured retries preserve the previous policy.
    pub fn run(
        &mut self,
        pass: Pass,
        cancel: &AtomicBool,
        mut save: impl FnMut(Attempt, &[u8]) -> Result<bool, String>,
    ) -> End {
        if self.read_only {
            return End::CacheFailed(
                "Checkpoint unchanged. Fix the cache error and reopen before trying again.".into(),
            );
        }
        for (index, flop) in self.plan.flops.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return End::Cancelled;
            }
            let prior = &self.checkpoint.states[index];
            if !prior.eligible(pass) {
                continue;
            }
            let remaining = self.remaining_seconds();
            if remaining <= 0. {
                return End::Deadline;
            }
            let start = Instant::now();
            let cards = flop.cards;
            let solved = super::solve(self.plan.template, cards, self.plan.engine, cancel, || {
                remaining - start.elapsed().as_secs_f64()
            });
            let outcome = State::of(&solved);
            let replaced = outcome.improves(prior);
            if let Err(e) =
                self.checkpoint
                    .update(&self.plan, index, replaced.then_some(solved), start)
            {
                self.read_only = true;
                return End::CacheFailed(format!("Board {} was not saved. {e}", index + 1));
            }
            if outcome == State::Pending {
                return End::Cancelled;
            }
            let attempt = Attempt {
                index,
                cards,
                outcome,
                replaced,
            };
            match save(attempt, self.cache()) {
                Err(e) => return End::SaveFailed(e),
                Ok(false) => return End::Paused,
                Ok(true) => {}
            }
        }
        End::Finished
    }
}
