//! Opt-in cache of a selected flop comparison for trusted local use only.
//! Keep the original inputs separately. The checksum detects damage, not
//! forgery. Never open imported data here. No files or training state are used.
//!
//! Run both operations off the UI thread. In addition to the ordinary comparison
//! and drill budgets, allow the cache payload, a single temporary WSOL snapshot
//! and ordinary snapshot validation scratch. Restore borrows the cache bytes.

mod checkpoint;
pub(super) use checkpoint::Checkpoint;

use super::{
    Card, Engine, Flop, Method, Mode, Progress, Request, Solved, Source, Spot, Status, Tree, drill,
};
use crate::navigation::snapshot::{checksum, comparison_identity};
use crate::postflop::update::{Predictive, Schedule};
use std::sync::atomic::{AtomicBool, Ordering};

/// Hard payload limit. Bound any external read to this many bytes plus one.
pub const MAX_BYTES: usize = 32 << 20;
const MAGIC: &[u8] = b"WFCP\x01";
const MAX_ERROR: usize = 1024;
// Elapsed values are seconds from Instant. Allow a nanosecond when
// combining separately rounded intervals. WSOL deadlines match bit for bit.
const ROUNDING: f64 = 1e-9;
const FULL: &str = "Comparison exceeds the cache budget. Keep working with the current result.";

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Capped at [drill::MAX_BYTES]. Zero keeps just the comparison on both runs.
    pub drill_bytes: usize,
    /// Capped at [MAX_BYTES]. This does not change the drill or solver limits.
    pub cache_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            drill_bytes: drill::MAX_BYTES,
            cache_bytes: MAX_BYTES,
        }
    }
}

pub struct Comparison {
    pub set: drill::Set,
    /// All selected boards, including omissions, or a reason caching failed.
    pub cache: Result<Vec<u8>, String>,
}

/// Like [drill::compare_all], capturing each measured policy before dropping it.
/// Snapshot work counts toward the shared clock. Per-board times still end
/// after projection. Stopping leaves the remaining board statuses in the cache.
///
/// ```no_run
/// # use wsolver::{Spot, reports::flops::strategy::{archive, Engine}};
/// # use std::sync::atomic::AtomicBool;
/// # fn example(spot: &Spot, picks: &[[u8; 3]], stop: &AtomicBool) -> Result<(), String> {
/// let result = archive::compare_all(spot, picks, Engine::Native, 60.,
///     archive::Limits::default(), stop, |_| true)?;
/// if let Ok(bytes) = &result.cache {
///     let opened = archive::restore(spot, picks, Engine::Native, bytes, stop)?;
///     assert_eq!(opened.bytes(), result.set.bytes());
/// }
/// # Ok(()) }
/// ```
pub fn compare_all(
    template: &Spot,
    boards: &[[Card; 3]],
    engine: Engine,
    max_seconds: f64,
    limits: Limits,
    cancel: &AtomicBool,
    proceed: impl FnMut(Progress) -> bool,
) -> Result<Comparison, String> {
    let drill_bytes = limits.drill_bytes.min(drill::MAX_BYTES);
    let mut writer = Writer::start(max_seconds, limits);
    let set = drill::collect(template, drill_bytes, |store| {
        super::run(
            template,
            boards,
            Request::Practice(store),
            Source::Live(engine, Some(&mut writer)),
            max_seconds,
            cancel,
            proceed,
        )
    })
    .map_err(bounded_error)?;
    let cache = writer.finish(set.batch().seconds).map_err(bounded_error);
    Ok(Comparison { set, cache })
}

/// Rebuild every summary and the originally budgeted drills without solving.
/// Board order matters. Card order within a physical flop is immaterial.
/// The returned times and stop reasons describe the original run. A fresh
/// cancellation flag interrupts between boards and decisions, returning no set.
pub fn restore(
    template: &Spot,
    boards: &[[Card; 3]],
    engine: Engine,
    bytes: &[u8],
    cancel: &AtomicBool,
) -> Result<drill::Set, String> {
    check_cancel(cancel)?;
    let (reader, drill_bytes) = Reader::open(bytes, engine)?;
    let seconds = reader.budget;
    drill::collect(template, drill_bytes, |store| {
        super::run(
            template,
            boards,
            Request::Practice(store),
            Source::Cached(reader),
            seconds,
            cancel,
            |_| false,
        )
    })
    .map_err(bounded_error)
}

// Read the entire archive (including the trailer) but project just this decision.
// No practice collector or live source is constructed on this path.
pub(super) fn project(
    template: &Spot,
    boards: &[[Card; 3]],
    engine: Engine,
    bytes: &[u8],
    line: &[&str],
    cancel: &AtomicBool,
) -> Result<super::Batch, String> {
    check_cancel(cancel)?;
    let (reader, _) = Reader::open(bytes, engine)?;
    let budget = reader.budget;
    super::run(
        template,
        boards,
        Request::One(line),
        Source::Cached(reader),
        budget,
        cancel,
        |_| false,
    )
    .map_err(bounded_error)
}

// Native parse errors can include an entire input token.
pub(super) fn bounded_error(message: String) -> String {
    if message.len() > MAX_ERROR {
        "Invalid comparison input. Check the board, ranges and decision keys.".into()
    } else {
        message
    }
}

pub(super) fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Opening flop comparison cancelled.".into())
    } else {
        Ok(())
    }
}

// Regenerate from checked inputs. Even an entirely blocked selection must
// match the original method, requested sharing, columns and board order.
fn identity(
    template: &Spot,
    tree: &Tree,
    boards: &[[Card; 3]],
    engine: Engine,
) -> Result<Vec<u8>, String> {
    let mut bytes = comparison_identity(template, tree)?;
    bytes.extend(match engine {
        Engine::Native => [0, 0],
        Engine::Compact { method, sharing } => {
            let id = match method {
                Method::Standard(Schedule::Stock) => 1,
                Method::Standard(Schedule::CfrPlus) => 2,
                Method::Standard(Schedule::DcfrPlus) => 3,
                Method::Standard(Schedule::Dcfr) => 4,
                Method::Standard(Schedule::Hs15) => 5,
                Method::Standard(Schedule::Hs30) => 6,
                Method::Predictive(Predictive::PcfrPlus) => 7,
                Method::Predictive(Predictive::PdcfrPlus) => 8,
                Method::Predictive(Predictive::Half) => 9,
            };
            [id, u8::from(sharing == Mode::Suits)]
        }
    });
    bytes.push(boards.len() as u8);
    bytes.extend_from_slice(boards.as_flattened());
    Ok(bytes)
}

const SOLVED: u8 = 0;
const BLOCKED: u8 = 1;
const CANCELLED: u8 = 2;
const EXPIRED: u8 = 3;
const FAILED: u8 = 4;

fn valid_error(message: &str) -> bool {
    message.len() <= MAX_ERROR
        && !message.trim().is_empty()
        && !message.chars().any(char::is_control)
}

pub(super) struct Writer {
    limit: usize,
    data: Result<Vec<u8>, String>,
}

impl Writer {
    fn start(max_seconds: f64, limits: Limits) -> Self {
        let drill_bytes = limits.drill_bytes.min(drill::MAX_BYTES);
        let mut writer = Writer {
            limit: limits.cache_bytes.min(MAX_BYTES),
            data: Ok(Vec::new()),
        };
        writer.append(&[
            MAGIC,
            &max_seconds.to_le_bytes(),
            &(drill_bytes as u32).to_le_bytes(),
        ]);
        writer
    }

    fn append(&mut self, parts: &[&[u8]]) {
        let Ok(data) = &mut self.data else { return };
        let extra: usize = parts.iter().map(|s| s.len()).sum();
        if extra > self.limit - data.len() || data.try_reserve_exact(extra).is_err() {
            self.data = Err(FULL.into());
            return;
        }
        for part in parts {
            data.extend_from_slice(part);
        }
    }

    pub(super) fn bind(&mut self, spot: &Spot, tree: &Tree, picks: &[[Card; 3]], engine: Engine) {
        match identity(spot, tree, picks, engine) {
            Ok(bytes) => self.append(&[&bytes]),
            Err(e) => self.data = Err(e),
        }
    }

    pub(super) fn board(&mut self, solved: &Result<Solved, Status>, seconds: f64) {
        if self.data.is_err() {
            return;
        }
        let elapsed = seconds.to_le_bytes();
        match solved {
            Ok(policy) => {
                let snapshot = match policy.method() {
                    crate::navigation::Method::Native => policy.snapshot(),
                    crate::navigation::Method::Compact(_) => policy.compact_snapshot(),
                };
                match snapshot {
                    Ok(bytes) => {
                        let limit = policy.tree().spot().max_seconds.unwrap_or(60.);
                        self.append(&[
                            &elapsed,
                            &[SOLVED],
                            &limit.to_le_bytes(),
                            &(bytes.len() as u32).to_le_bytes(),
                            &bytes,
                        ]);
                    }
                    Err(e) => self.data = Err(e),
                }
            }
            Err(Status::Blocked) => self.append(&[&elapsed, &[BLOCKED]]),
            Err(Status::Cancelled) => self.append(&[&elapsed, &[CANCELLED]]),
            Err(Status::Expired) => self.append(&[&elapsed, &[EXPIRED]]),
            Err(Status::Failed(e)) if valid_error(e) => {
                self.append(&[
                    &elapsed,
                    &[FAILED],
                    &(e.len() as u32).to_le_bytes(),
                    e.as_bytes(),
                ]);
            }
            Err(_) => self.data = Err("Cannot cache this board outcome.".into()),
        }
    }

    fn finish(mut self, seconds: f64) -> Result<Vec<u8>, String> {
        self.append(&[&seconds.to_le_bytes()]);
        if let Ok(data) = &self.data {
            self.append(&[&checksum(data).to_le_bytes()]);
        }
        self.data
    }
}

// Lengths from the cache only select borrowed slices. Restore at most one
// checked snapshot at a time, using the exact original board deadline.
pub(super) struct Reader<'a> {
    data: &'a [u8],
    engine: Engine,
    budget: f64,
    seconds: f64,
    elapsed: f64,
    last_limit: f64,
    cancelled: bool,
}

impl<'a> Reader<'a> {
    fn open(bytes: &'a [u8], engine: Engine) -> Result<(Self, usize), String> {
        if bytes.len() > MAX_BYTES {
            return Err("Flop comparison exceeds 32 MiB.".into());
        }
        let (payload, saved) = bytes.split_last_chunk().ok_or("Truncated comparison.")?;
        if checksum(payload) != u64::from_le_bytes(*saved) {
            return Err("Flop comparison checksum mismatch.".into());
        }
        let (body, total) = payload
            .split_last_chunk()
            .ok_or("Missing comparison time.")?;
        let seconds = f64::from_le_bytes(*total);
        if seconds.is_sign_negative() || std::time::Duration::try_from_secs_f64(seconds).is_err() {
            return Err("Invalid comparison time.".into());
        }
        let mut reader = Self {
            data: body
                .strip_prefix(MAGIC)
                .ok_or("Unsupported flop comparison version.")?,
            engine,
            seconds,
            budget: 0.,
            elapsed: 0.,
            last_limit: f64::INFINITY,
            cancelled: false,
        };
        reader.budget = f64::from_le_bytes(reader.take()?);
        let drill_bytes = u32::from_le_bytes(reader.take()?) as usize;
        if drill_bytes > drill::MAX_BYTES {
            return Err("Invalid drill budget.".into());
        }
        Ok((reader, drill_bytes))
    }

    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (bytes, rest) = self
            .data
            .split_first_chunk()
            .ok_or("Truncated board record.")?;
        self.data = rest;
        Ok(*bytes)
    }

    fn block(&mut self, cap: usize) -> Result<&'a [u8], String> {
        let size = u32::from_le_bytes(self.take()?) as usize;
        if size > cap {
            return Err("Oversized board record.".into());
        }
        let (bytes, rest) = self
            .data
            .split_at_checked(size)
            .ok_or("Truncated board data.")?;
        self.data = rest;
        Ok(bytes)
    }

    pub(super) fn bind(
        &mut self,
        spot: &Spot,
        tree: &Tree,
        picks: &[[Card; 3]],
    ) -> Result<(), String> {
        let expected = identity(spot, tree, picks, self.engine)?;
        self.data = self
            .data
            .strip_prefix(expected.as_slice())
            .ok_or("Comparison setup, method or ordered flops differ.")?;
        Ok(())
    }

    pub(super) fn board(
        &mut self,
        template: &Spot,
        flop: &Flop,
    ) -> Result<(Result<Solved, Status>, f64), String> {
        let seconds = f64::from_le_bytes(self.take()?);
        if !seconds.is_finite() || seconds.is_sign_negative() || seconds > self.seconds {
            return Err("Invalid board time.".into());
        }
        let [tag] = self.take()?;
        if (tag == BLOCKED) != (flop.mass == 0.)
            || (self.cancelled && !matches!(tag, BLOCKED | CANCELLED))
        {
            return Err("Inconsistent blocked or cancelled board.".into());
        }
        let cap = template.max_seconds.unwrap_or(60.);
        // Lower bound on the original clock, excluding catalog and caller time.
        let mut elapsed = self.elapsed + seconds;
        let outcome = match tag {
            SOLVED | FAILED if self.elapsed >= self.budget => {
                return Err("Board started after the comparison expired.".into());
            }
            BLOCKED => Err(Status::Blocked),
            CANCELLED => {
                self.cancelled = true;
                Err(Status::Cancelled)
            }
            EXPIRED => {
                // Compact can also hit its own limit before its first measurement.
                if matches!(self.engine, Engine::Native) || seconds < cap {
                    if self.seconds < self.budget {
                        return Err("Board expired before its deadline.".into());
                    }
                    elapsed = elapsed.max(self.budget);
                }
                Err(Status::Expired)
            }
            FAILED => {
                let message = std::str::from_utf8(self.block(MAX_ERROR)?)
                    .map_err(|_| "Invalid failure text.")?;
                if !valid_error(message) {
                    return Err("Invalid board failure.".into());
                }
                Err(Status::Failed(message.to_owned()))
            }
            SOLVED => {
                let limit = f64::from_le_bytes(self.take()?);
                if !(limit > 0. && limit <= cap && limit <= self.last_limit && limit <= self.budget)
                    || limit > self.budget - self.elapsed + ROUNDING
                    || limit < cap.min(self.budget - self.seconds) - ROUNDING
                {
                    return Err("Invalid saved board deadline.".into());
                }
                self.last_limit = limit;
                let bytes = self.block(crate::navigation::MAX_SNAPSHOT_BYTES)?;
                let tree = super::board_tree(template, flop.cards, || limit)
                    .map_err(|_| "Invalid saved flop tree.")?;
                let policy = match self.engine {
                    Engine::Native => tree.restore(bytes)?,
                    Engine::Compact { method, sharing } => {
                        tree.restore_compact(bytes, method, sharing)?
                    }
                };
                let measured = policy.solution();
                if measured.seconds > seconds
                    || (measured.stopped == crate::Stop::Deadline && seconds < limit)
                {
                    return Err("Solve time conflicts with the board record.".into());
                }
                if limit < cap {
                    elapsed = elapsed.max(self.budget - limit + measured.seconds);
                }
                Ok(policy)
            }
            _ => return Err("Unknown board outcome.".into()),
        };
        self.elapsed = elapsed;
        Ok((outcome, seconds))
    }

    pub(super) fn finish(self, cancel: &AtomicBool) -> Result<f64, String> {
        check_cancel(cancel)?;
        if !self.data.is_empty() || self.elapsed > self.seconds + ROUNDING {
            return Err("Unexpected comparison data or duration.".into());
        }
        Ok(self.seconds)
    }
}
