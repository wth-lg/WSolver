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
    boundaries: Vec<Boundary>,
    limit: usize,
}

// State of the archive validator immediately before a board.
#[derive(Clone, Copy)]
struct Boundary {
    offset: usize,
    elapsed: f64,
    last_limit: f64,
    cancelled: bool,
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
        let header = writer.data.as_ref().map_err(Clone::clone)?;
        let limit = writer.limit;
        let header_len = header.len();
        let bytes = if let Some(saved) = previous {
            if saved.len() > limit {
                return Err(super::FULL.into());
            }
            let body = saved
                .strip_prefix(header.as_slice())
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
        let (mut reader, _) = Reader::open(&bytes, plan.engine)?;
        let end = bytes.len() - TRAILER;
        reader.data = bytes.get(header_len..end).ok_or("Truncated comparison.")?;
        let mut checkpoint = Self {
            bytes: Vec::new(),
            states: Vec::new(),
            seconds: reader.seconds,
            boundaries: Vec::new(),
            limit,
        };
        checkpoint.scan(plan, reader, end, cancel)?;
        checkpoint.bytes = bytes;
        Ok(checkpoint)
    }

    fn scan(
        &mut self,
        plan: &Plan<'_>,
        mut reader: Reader<'_>,
        end: usize,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        for flop in &plan.flops[self.states.len()..] {
            check_cancel(cancel)?;
            self.boundaries.push(Boundary {
                offset: end - reader.data.len(),
                elapsed: reader.elapsed,
                last_limit: reader.last_limit,
                cancelled: reader.cancelled,
            });
            let (outcome, _) = reader.board(plan.template, flop)?;
            self.states.push(State::of(&outcome));
        }
        reader.finish(cancel)?;
        Ok(())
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
        let end = self.bytes.len() - TRAILER;
        let next = if let Some(outcome) = replacement {
            let seconds = start.elapsed().as_secs_f64();
            let start = self.boundaries[index].offset;
            let tail = self.boundaries.get(index + 1).map_or(end, |b| b.offset);
            writer.append(&[&self.bytes[..start]]);
            writer.board(&outcome, seconds);
            writer.append(&[&self.bytes[tail..end]]);
            index
        } else {
            writer.append(&[&self.bytes[..end]]);
            self.states.len()
        };
        // The prefix is byte-identical and total time can only increase. Recheck
        // the changed record and all later deadlines, including on earlier retries.
        let mut candidate = Self {
            bytes: Vec::new(),
            states: self.states[..next].to_vec(),
            seconds: self.seconds,
            boundaries: self.boundaries[..next].to_vec(),
            limit: self.limit,
        };
        if let Some(b) = self.boundaries.get(next) {
            let data = writer.data.as_ref().map_err(Clone::clone)?;
            let reader = Reader {
                data: &data[b.offset..],
                engine: plan.engine,
                budget: plan.budget,
                seconds: self.seconds + start.elapsed().as_secs_f64(),
                elapsed: b.elapsed,
                last_limit: b.last_limit,
                cancelled: b.cancelled,
            };
            candidate.scan(plan, reader, data.len(), &false.into())?;
        }
        candidate.seconds += start.elapsed().as_secs_f64();
        candidate.bytes = writer.finish(candidate.seconds)?;
        *self = candidate;
        Ok(())
    }
}
