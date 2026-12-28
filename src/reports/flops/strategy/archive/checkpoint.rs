//! Edit whole WFCP records. Never decode a policy just to serialize it again.
use super::{Reader, Solved, Status, Tree, Writer, check_cancel};
use crate::reports::flops::strategy::resume::{Plan, State};
use std::{sync::atomic::AtomicBool, time::Instant};

// Total time and checksum follow the last record.
const TRAILER: usize = 16;

pub(in crate::reports::flops::strategy) struct Checkpoint {
    pub bytes: Vec<u8>,
    pub states: Vec<State>,
    pub seconds: f64,
    offsets: Vec<usize>,
    limit: usize,
}

impl Checkpoint {
    pub fn open(
        plan: &Plan<'_>,
        previous: Option<&[u8]>,
        cancel: &AtomicBool,
        start: Instant,
    ) -> Result<Self, String> {
        let mut writer = Writer::start(plan.budget, plan.limits);
        let picks: Vec<_> = plan.flops.iter().map(|f| f.cards).collect();
        writer.bind(
            plan.template,
            &Tree::new(plan.template.clone())?,
            &picks,
            plan.engine,
        );
        let header = writer.data.as_ref().map_err(Clone::clone)?.len();
        let limit = writer.limit;
        let bytes = if let Some(saved) = previous {
            if saved.len() > limit {
                return Err(super::FULL.into());
            }
            let body = saved
                .strip_prefix(writer.data.as_ref().map_err(Clone::clone)?.as_slice())
                .ok_or("Comparison setup, engine, ordered flops or budgets differ.")?;
            writer.append(&[body]);
            writer.data?
        } else {
            for flop in &plan.flops {
                let status = if flop.mass == 0. {
                    Status::Blocked
                } else {
                    Status::Cancelled
                };
                writer.board(&Err(status), 0.);
            }
            writer.finish(start.elapsed().as_secs_f64())?
        };
        Self::read(plan, bytes, header, limit, cancel)
    }

    // Same checks as restore, including cross-board deadlines on out-of-order retries.
    fn read(
        plan: &Plan<'_>,
        bytes: Vec<u8>,
        header: usize,
        limit: usize,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let (mut reader, _) = Reader::open(&bytes, plan.engine)?;
        let end = bytes.len() - TRAILER;
        reader.data = bytes.get(header..end).ok_or("Truncated comparison.")?;
        let mut states = Vec::with_capacity(plan.flops.len());
        let mut offsets = Vec::with_capacity(plan.flops.len() + 1);
        for flop in &plan.flops {
            check_cancel(cancel)?;
            offsets.push(end - reader.data.len());
            let (outcome, _) = reader.board(plan.template, flop)?;
            states.push(State::of(&outcome));
        }
        offsets.push(end);
        let seconds = reader.finish(cancel)?;
        Ok(Self {
            bytes,
            states,
            seconds,
            offsets,
            limit,
        })
    }

    pub fn update(
        &mut self,
        plan: &Plan<'_>,
        index: usize,
        replacement: Option<Result<Solved, Status>>,
        start: Instant,
    ) -> Result<(), String> {
        let mut writer = Writer {
            limit: self.limit,
            data: Ok(Vec::new()),
        };
        let mut tail = 0;
        if let Some(outcome) = replacement {
            let seconds = start.elapsed().as_secs_f64();
            writer.append(&[&self.bytes[..self.offsets[index]]]);
            writer.board(&outcome, seconds);
            tail = self.offsets[index + 1];
        }
        writer.append(&[&self.bytes[tail..self.bytes.len() - TRAILER]]);
        let bytes = writer.finish(self.seconds + start.elapsed().as_secs_f64())?;
        // Finish an already measured board even if cancellation arrives while saving.
        *self = Self::read(plan, bytes, self.offsets[0], self.limit, &false.into())?;
        Ok(())
    }
}
