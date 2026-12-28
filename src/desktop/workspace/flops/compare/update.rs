//! Only an explicitly reopened slot can start a pass. Project the last published
//! bytes even if a later board was measured but could not be saved.
use super::{Data, Results, SECONDS, Tree};
use crate::desktop::store::reports::{Entry, Grouping, Writer};
use eframe::egui::Context;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::{self, Receiver},
    },
    thread,
};
use wsolver::reports::flops::strategy::{
    Engine, Status, archive,
    resume::{End, Pass, Session, State},
};

pub(super) struct Counts {
    pub measured: usize,
    pub qualified: usize,
    pub blocked: usize,
    pub pending: usize,
    pub misses: usize,
    pub left: f64,
}

impl Counts {
    // Eligibility is per measured board, independent of the displayed decision.
    pub fn of(results: &Results) -> Self {
        let batch = results.set.batch();
        let rows = &batch.reports[0].rows;
        let measured = rows.iter().filter(|r| r.measurement.is_some()).count();
        let qualified = rows
            .iter()
            .filter(|r| {
                r.measurement
                    .as_ref()
                    .is_some_and(|m| m.stopped == wsolver::Stop::Target)
            })
            .count();
        let blocked = rows
            .iter()
            .filter(|r| matches!(r.status, Status::Blocked))
            .count();
        let pending = rows
            .iter()
            .filter(|r| matches!(r.status, Status::Cancelled))
            .count();
        Self {
            measured,
            qualified,
            blocked,
            pending,
            misses: rows.len() - qualified - blocked - pending,
            left: (f64::from(SECONDS) - batch.seconds).max(0.),
        }
    }
}

#[derive(Default)]
pub(super) struct Signals {
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
    pub saved: AtomicUsize,
}

pub(super) struct Job {
    pub signals: Arc<Signals>,
    pub total: usize,
    pub rx: Receiver<Result<Update, String>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.signals.cancel.store(true, Relaxed);
    }
}

pub(super) struct Update {
    pub entry: Entry,
    pub comparison: archive::Comparison,
    pub status: &'static str,
    pub notice: Option<String>,
}

struct Request {
    entry: Entry,
    tree: Arc<Tree>,
    engine: Engine,
    boards: Vec<[u8; 3]>,
    decision: usize,
    by: Grouping,
    focus: Option<usize>,
    pass: Pass,
}

impl Job {
    pub fn start(
        ctx: &Context,
        data: &Data,
        results: &Results,
        decision: usize,
        pass: Pass,
    ) -> Result<Self, String> {
        let counts = Counts::of(results);
        let total = match pass {
            Pass::Pending => counts.pending,
            Pass::Retry => counts.misses,
        };
        let request = Request {
            entry: results
                .reopened
                .clone()
                .ok_or("Reopen the saved report first.")?,
            tree: data.tree.clone(),
            engine: data.engine(),
            boards: results
                .set
                .batch()
                .runs
                .iter()
                .map(|run| run.cards)
                .collect(),
            decision,
            by: results.by,
            focus: results.focus,
            pass,
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let signals = Arc::new(Signals::default());
        let control = signals.clone();
        let ctx = ctx.clone();
        thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(request.run(&control, &ctx));
                ctx.request_repaint();
            })
            .map_err(|_| "Could not start the report update.")?;
        Ok(Self { signals, total, rx })
    }
}

impl Request {
    fn run(self, signals: &Signals, ctx: &Context) -> Result<Update, String> {
        let (mut writer, mut confirmed) = Writer::begin(self.entry)?;
        let spot = self.tree.spot();
        let line = &self.tree.decisions()[self.decision].line;
        let mut session = Session::open(
            spot,
            &self.boards,
            self.engine,
            SECONDS.into(),
            archive::Limits::default(),
            Some(&confirmed),
            &signals.cancel,
        )?;
        let mut publish = |confirmed: &mut Vec<u8>, bytes: &[u8]| -> Result<(), String> {
            confirmed
                .try_reserve_exact(bytes.len().saturating_sub(confirmed.len()))
                .map_err(|_| "Could not hold the next checkpoint.")?;
            writer.replace(bytes, line, self.by, self.focus)?;
            confirmed.clear();
            confirmed.extend_from_slice(bytes);
            Ok(())
        };
        let mut improved = 0;
        let mut end = session.run(self.pass, &signals.cancel, |attempt, bytes| {
            publish(&mut confirmed, bytes)?;
            signals.saved.fetch_add(1, Relaxed);
            improved += usize::from(
                attempt.replaced
                    && matches!(
                        attempt.outcome,
                        State::Qualified | State::Provisional { .. }
                    ),
            );
            ctx.request_repaint();
            Ok(!signals.pause.load(Relaxed))
        });
        // Compact may spend part of the clock without producing a policy.
        if end == End::Cancelled
            && session.cache() != confirmed
            && let Err(e) = publish(&mut confirmed, session.cache())
        {
            end = End::SaveFailed(e);
        }
        let (status, notice) = match end {
            End::SaveFailed(e) | End::CacheFailed(e) => (
                "Stopped",
                Some(format!(
                    "{e} Showing the last saved result. Reopen before trying again."
                )),
            ),
            End::Cancelled => ("Cancelled", None),
            End::Paused => ("Paused", None),
            End::Deadline => ("Time limit", None),
            End::Finished if self.pass == Pass::Retry && improved == 0 => ("No improvement", None),
            End::Finished => ("Updated", None),
        };
        drop(session);
        let set = archive::restore(spot, &self.boards, self.engine, &confirmed, &false.into())?;
        Ok(Update {
            entry: writer.entry(),
            status,
            notice,
            comparison: archive::Comparison {
                set,
                cache: Ok(confirmed),
            },
        })
    }
}
