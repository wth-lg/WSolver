mod identity;

use super::super::{Cuts, Output, Plan};
use super::*;
use crate::postflop::{
    CheckpointScope,
    update::{METHODS, Predictive},
};
pub(super) use identity::source;
use siphasher::sip::SipHasher13;
use std::{
    hash::Hasher,
    io::{self, Read, Write},
};

const BLOCK: usize = 4096;
const INVALID: &str = "invalid Compact checkpoint";

impl Session {
    // WSST, schema 2 (explicit bytes), numeric ABI 1. Bump the ABI on any
    // change to Stock, traversal, discounting, row order, reductions or
    // measurement semantics, even if the physical layout stays the same.
    pub(crate) const STOCK_VERSION: u64 = u64::from_le_bytes(*b"WSST\x02\0\x01\0");

    // A persistent tag identifies one numerical rule. Do not use the
    // order of METHODS or an enum discriminant as its on-disk identity.
    fn checkpoint_version(method: Method) -> u64 {
        let id = match method {
            Method::Standard(Schedule::Stock) => return Self::STOCK_VERSION,
            Method::Standard(Schedule::Hs15) => 1,
            Method::Standard(Schedule::Hs30) => 2,
            Method::Standard(Schedule::CfrPlus) => 3,
            Method::Standard(Schedule::DcfrPlus) => 4,
            Method::Standard(Schedule::Dcfr) => 5,
            Method::Predictive(Predictive::PcfrPlus) => 6,
            Method::Predictive(Predictive::PdcfrPlus) => 7,
            Method::Predictive(Predictive::Half) => 8,
        };
        // WSCF, schema 1, method, numeric ABI 1.
        u64::from_le_bytes([b'W', b'S', b'C', b'F', 1, id, 1, 0])
    }

    pub(crate) fn checkpoint_method(version: u64) -> Option<Method> {
        METHODS.iter().find_map(|&(method, ..)| {
            (Self::checkpoint_version(method) == version).then_some(method)
        })
    }

    fn checkpoint_state(&self) -> Result<(u64, Measurement<'_>), String> {
        let t = &self.trainer;
        if self.closed || t.rake.enabled() || !t.layout.locks.is_empty() || !t.prices.is_empty() {
            return Err("requires an open, unlocked, unraked Compact session".into());
        }
        let m = self.latest().ok_or("measure a round before saving")?;
        let source = self
            .checkpoint_source
            .ok_or("checkpoints require a full street start without root values")?;
        let round = m.progress.iterations;
        if !boundary(round, self.run.cap) || reason(self.run, m.progress) != m.stopped {
            return Err(INVALID.into());
        }
        Ok((source, m))
    }

    pub(crate) fn navigation_checkpoint(&self) -> Result<Measurement<'_>, String> {
        let (_, measurement) = self.checkpoint_state()?;
        if measurement.method != Method::Standard(Schedule::Stock) {
            return Err("Navigator checkpoints require Stock.".into());
        }
        require_scheduled(measurement.progress.iterations)?;
        Ok(measurement)
    }

    /// Stream regrets, average sums and any prediction at an open, unraked, unlocked
    /// measurement (round one, any multiple of ten or the current cap). Requires
    /// a full street start without root values. A disabled fee restores as zero.
    /// Saving counts as idle time. The stream takes [Measurement::payload_bytes]
    /// plus 88 bytes and is separate from browsable results.
    ///
    /// Keep the original Spot and requested mode alongside the stream in
    /// trusted local storage. Checksums detect accidental damage only. Use
    /// the same build for both calls. The caller must discard partial writes
    /// and handle durable publication. Cancellation is polled between blocks
    /// and cannot interrupt a blocked reader or writer.
    ///
    /// ```
    /// use std::ops::ControlFlow;
    /// use wsolver::{postflop::{Session, sharing::Mode, update::Schedule}, river::Rake};
    /// let stop = &false.into();
    /// let spot: wsolver::Spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
    /// let mut live = Session::new(spot.clone(), Mode::Physical, Schedule::Stock, Rake::default(), stop)?;
    /// live.advance(80, 0., stop, |_| ControlFlow::Break(()))?;
    /// let mut bytes = Vec::new(); // Small example. Stream large states directly.
    /// live.write_checkpoint(&mut bytes, stop)?;
    /// drop(live);
    /// let mut live = Session::read_checkpoint(spot, Mode::Physical, &bytes[..], stop)?;
    /// assert_eq!(live.latest().unwrap().progress.iterations, 1);
    /// let result = live.advance(80, 0., stop, |_| ControlFlow::Continue(()))?;
    /// assert_eq!(result.progress.iterations, 80);
    /// # Ok::<(), String>(())
    /// ```
    pub fn write_checkpoint(&self, writer: impl Write, cancel: &AtomicBool) -> Result<(), String> {
        self.write_for(writer, CheckpointScope::Build, cancel)
    }

    pub(crate) fn write_for(
        &self,
        mut writer: impl Write,
        scope: CheckpointScope,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check_cancel(cancel)?;
        let (source, measurement) = self.checkpoint_state()?;
        let t = &self.trainer;
        let p = measurement.progress;
        let round = p.iterations;
        let header = [
            Self::checkpoint_version(measurement.method),
            identity::geometry(scope, source, self.requested, &t.layout, t.sharing.as_ref())?,
            measurement.payload_bytes as u64,
            self.active.as_nanos() as u64,
            p.seconds.to_bits(),
            u64::from(round),
            u64::from(self.run.cap),
            u64::from(self.run.target.to_bits()),
            identity::audit(self),
        ];
        check_cancel(cancel)?;
        let mut hash = SipHasher13::new();
        hash.write(header.map(u64::to_le_bytes).as_flattened());
        for word in header.into_iter().chain([hash.finish()]) {
            writer.write_all(&word.to_le_bytes()).map_err(io_error)?;
        }
        let mut buffer = [0; BLOCK * 4];
        let planes = [&t.regrets, &t.sums].into_iter().chain(&t.prediction);
        for (plane, bounds) in planes.zip(bounds(&t.layout, measurement.method, round)) {
            for chunk in plane.chunks(BLOCK) {
                check_cancel(cancel)?;
                let bytes = &mut buffer[..size_of_val(chunk)];
                for (&value, out) in chunk.iter().zip(bytes.as_chunks_mut::<4>().0) {
                    validate(value, &bounds)?;
                    *out = value.to_le_bytes();
                }
                hash.write(bytes);
                writer.write_all(bytes).map_err(io_error)?;
            }
        }
        check_cancel(cancel)?;
        writer
            .write_all(&hash.finish().to_le_bytes())
            .map_err(io_error)?;
        writer.flush().map_err(io_error)?;
        check_cancel(cancel)
    }

    /// Restore a private stream from [Self::write_checkpoint] into a fresh
    /// session. Supply the identical original Spot (including text, limits,
    /// threads and ordered lines) and requested mode. The current round cap
    /// and target come from the measurement. No navigation revision, earlier
    /// fallback report or history is transferred. Navigation callers need a
    /// new owner token and a scheduled fallback before extending an off-grid cap.
    ///
    /// The caller's checked layout determines every allocation. Allow a
    /// 16 KiB stack buffer and temporary recipe bytes in addition to normal
    /// setup. Pass a reader ending exactly at the checkpoint. Active time
    /// includes reading, rebuilding and remeasuring both seats without a
    /// training pass. The historical progress timestamp stays unchanged.
    pub fn read_checkpoint(
        spot: Spot,
        requested: Mode,
        reader: impl Read,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        Self::read_for(spot, requested, reader, cancel, None)
    }

    pub(crate) fn read_navigation_checkpoint(
        scope: CheckpointScope,
        spot: Spot,
        requested: Mode,
        reader: impl Read,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        Self::read_for(spot, requested, reader, cancel, Some(scope))
    }

    fn read_for(
        spot: Spot,
        requested: Mode,
        mut reader: impl Read,
        cancel: &AtomicBool,
        navigation: Option<CheckpointScope>,
    ) -> Result<Self, String> {
        let began = Instant::now();
        check_cancel(cancel)?;
        let mut header = [0; 9];
        for word in &mut header {
            *word = read_word(&mut reader)?;
        }
        let [
            version,
            geometry,
            payload,
            nanos,
            seconds,
            round,
            cap,
            target,
            audit,
        ] = header;
        let mut hash = SipHasher13::new();
        hash.write(header.map(u64::to_le_bytes).as_flattened());
        let method = Self::checkpoint_method(version).ok_or("unsupported Compact checkpoint")?;
        if read_word(&mut reader)? != hash.finish() {
            return Err("damaged Compact checkpoint header".into());
        }
        let round = u32::try_from(round).map_err(|_| INVALID)?;
        let cap = u32::try_from(cap).map_err(|_| INVALID)?;
        let target = f32::from_bits(u32::try_from(target).map_err(|_| INVALID)?);
        let run = Run {
            method,
            cap,
            target,
        };
        run.check_limits(spot.max_iterations, round)?;
        let active = Duration::from_nanos(nanos);
        let seconds = f64::from_bits(seconds);
        if !boundary(round, cap)
            || !(0.0..=active.as_secs_f64()).contains(&seconds)
            || active.as_secs_f64() >= spot.max_seconds.unwrap_or(60.)
        {
            return Err(INVALID.into());
        }
        if navigation.is_some() {
            if method != Method::Standard(Schedule::Stock) {
                return Err(INVALID.into());
            }
            require_scheduled(round)?;
        }
        check_cancel(cancel)?;
        let source = source(&spot, run.method)
            .ok_or("checkpoint requires an unlocked full street start without root values")?;
        let start = began.checked_sub(active).ok_or(INVALID)?;
        let (plan, clock) = Trainer::prepare_at(spot, cancel, requested, Cuts::NONE, start)?;
        let quote = plan.estimate(method)?;
        if navigation.is_some() && !quote.fits_live() {
            return Err(format!(
                "live Compact training with a navigator needs {} bytes, above max_memory_mb",
                quote.live_bytes
            ));
        }
        if !quote.fits_with_reports()
            || payload != quote.payload_bytes as u64
            || geometry
                != identity::geometry(
                    navigation.unwrap_or(CheckpointScope::Build),
                    source,
                    requested,
                    &plan.layout,
                    plan.sharing.as_ref(),
                )?
        {
            return Err("checkpoint does not match the Compact setup or budget".into());
        }
        let size = plan.sizing(quote.threads);
        let trainer = Trainer::allocate(plan, clock, size, Vec::new(), cancel)?;
        let mut session = Self::start(trainer, Some(source), requested, run, cancel)?;
        let t = &mut session.trainer;
        let mut buffer = [0; BLOCK * 4];
        let planes = [&mut t.regrets, &mut t.sums]
            .into_iter()
            .chain(&mut t.prediction);
        for (plane, bounds) in planes.zip(bounds(&t.layout, method, round)) {
            for chunk in plane.chunks_mut(BLOCK) {
                t.clock.check(cancel)?;
                let bytes = &mut buffer[..size_of_val(chunk)];
                reader.read_exact(bytes).map_err(io_error)?;
                hash.write(bytes);
                for (cell, raw) in chunk.iter_mut().zip(bytes.as_chunks::<4>().0) {
                    *cell = f32::from_le_bytes(*raw);
                    validate(*cell, &bounds)?;
                }
            }
        }
        t.clock.check(cancel)?;
        if read_word(&mut reader)? != hash.finish() || reader.read(&mut [0]).map_err(io_error)? != 0
        {
            return Err("damaged checkpoint or trailing data".into());
        }
        session.remeasure(round, seconds, cancel)?;
        if identity::audit(&session) != audit {
            return Err("restored profile disagrees with the saved measurement".into());
        }
        session.active = session.trainer.clock.start.elapsed();
        session.trainer.clock.check(cancel)?;
        Ok(session)
    }

    fn remeasure(&mut self, round: u32, seconds: f64, cancel: &AtomicBool) -> Result<(), String> {
        let t = &mut self.trainer;
        let mut reports = Output::Street(&mut self.reports);
        let pool = t.pool.take();
        let mut measure = || t.measure(round, self.run.cap, cancel, Some(&mut reports));
        let values = match &pool {
            Some(pool) => pool.install(measure),
            None => measure(),
        }?
        .ok_or(INVALID)?;
        t.pool = pool;
        let mut p = Trainer::progress(values, f64::from(t.layout.tree().spot().pot))?;
        p.seconds = seconds;
        t.publish(Some(&mut reports))?;
        self.last = Some((reason(self.run, p), p));
        Ok(())
    }
}

fn reason(run: Run, p: RakedProgress) -> SessionStop {
    run.stop(p)
        .map_or(SessionStop::Paused, SessionStop::Stopped)
}

fn boundary(round: u32, cap: u32) -> bool {
    (1..=cap).contains(&round) && (scheduled(round) || round == cap)
}

fn require_scheduled(round: u32) -> Result<(), String> {
    if !scheduled(round) {
        return Err(format!(
            "Round {round} cannot restart a navigator. Use round 1 or a multiple of 10."
        ));
    }
    Ok(())
}

// Each opponent combo has reach at most one. Each round adds at most
// the payoff span per opponent, with slack for chance sums and f32 rounding.
fn regret_limit(layout: &Layout, round: u32) -> f32 {
    let spot = layout.tree().spot();
    let [a, b] = layout.ranges();
    2. * round as f32 * a.len().max(b.len()) as f32 * (spot.pot + 2. * spot.stack)
}

// Regrets, accumulated strategy, then (for predictive rules) the
// next regret vector. The forecast can add up to one more payoff span.
// Only signed schedules can have a negative observed regret.
fn bounds(layout: &Layout, method: Method, round: u32) -> [std::ops::RangeInclusive<f32>; 3] {
    let limit = regret_limit(layout, round);
    let low = match method {
        Method::Standard(Schedule::Stock | Schedule::Hs15 | Schedule::Hs30 | Schedule::Dcfr) => {
            -limit
        }
        Method::Standard(Schedule::CfrPlus | Schedule::DcfrPlus) | Method::Predictive(_) => 0.,
    };
    [
        low..=limit,
        0.0..=round as f32,
        0.0..=regret_limit(layout, round + 1),
    ]
}

fn validate(value: f32, bounds: &std::ops::RangeInclusive<f32>) -> Result<(), String> {
    if !bounds.contains(&value) {
        return Err("invalid learned value in Compact checkpoint".into());
    }
    Ok(())
}

fn read_word(reader: &mut impl Read) -> Result<u64, String> {
    let mut bytes = [0; 8];
    reader.read_exact(&mut bytes).map_err(io_error)?;
    Ok(u64::from_le_bytes(bytes))
}

fn io_error(e: io::Error) -> String {
    format!("Compact checkpoint I/O failed: {e}")
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}
