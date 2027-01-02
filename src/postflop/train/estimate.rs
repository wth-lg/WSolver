use super::{Method, Mode, NodeKind, Preflight, Showdown, Spot, Trainer, walk, with_prediction};
use std::sync::atomic::AtomicBool;

/// Outer chance work in a complete traversal. This describes the split rule,
/// not worker utilization, the probability of a card or a time estimate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChanceWork {
    /// One complete board. No pool.
    River,
    /// Small forced showdowns use cached completions. No pool, but the
    /// memory model still reserves the full runout and workspace charges.
    Forced,
    /// A pool builds the boards even if the traversal is serial.
    Runouts {
        /// Opening-street lines that deal another card. Nested deals run serially.
        branches: usize,
        /// Of those lines, how many have later betting decisions.
        betting: usize,
        /// Cards visited per line after suit sharing, including blocked cards.
        cards_per_branch: usize,
        /// Lines split at the quoted thread count, including any split all-ins.
        parallel: usize,
        /// Largest supported thread setting that splits at least one line.
        /// None if even two threads would leave every line serial.
        max_split_threads: Option<usize>,
    },
}

/// Compact logical memory in bytes. Includes the template, ranges, runout
/// reservation, learned arrays and training workspace. Excludes input and
/// navigation metadata, temporary builders, worker stacks and allocator
/// overhead. Fit checks compare charges to the spot's cap, not available RAM.
#[derive(Clone, Copy, Debug)]
pub struct CompactEstimate {
    pub method: Method,
    pub threads: usize,
    pub requested: Mode,
    pub storage: Mode,
    pub physical_nodes: usize,
    /// Learned arrays without sharing, including any predictor.
    pub physical_payload_bytes: usize,
    /// Learned arrays in the selected storage mode, including any predictor.
    pub payload_bytes: usize,
    /// Training without opening-street reports.
    pub training_bytes: usize,
    /// One-shot navigation or a [crate::postflop::Session] with two report buffers.
    pub with_reports_bytes: usize,
    /// [crate::navigation::CompactSession] with one independent result.
    pub live_bytes: usize,
    /// Additional charge for each extra result retained while advancing.
    pub result_bytes: usize,
    pub limit_bytes: usize,
    pub chance: ChanceWork,
}

impl CompactEstimate {
    pub fn fits_training(&self) -> bool {
        self.training_bytes <= self.limit_bytes
    }

    pub fn fits_with_reports(&self) -> bool {
        self.with_reports_bytes <= self.limit_bytes
    }

    pub fn fits_live(&self) -> bool {
        self.live_bytes <= self.limit_bytes
    }
}

impl Preflight {
    /// Plan a Compact street start with `root_values` off, using the trainer's
    /// cancellation checks and setup deadline. The bounded layout must compile
    /// even when the training buffers exceed the cap. Run on a background thread.
    /// Navigation also requires [crate::navigation::Tree::new] on the original spot.
    pub fn new(spot: Spot, requested: Mode, cancel: &AtomicBool) -> Result<Self, String> {
        if spot.root_values {
            return Err("Turn off root_values or use native mode for per-hand root values.".into());
        }
        let (prepared, clock) = Trainer::prepare(spot, cancel, requested)?;
        clock.check(cancel)?;
        Ok(prepared)
    }

    /// Largest physical river fanout × (cells per card + both range widths)
    /// among turn lines. Counts all physical cards even when suits share work.
    /// This is a workload proxy, in neither bytes nor seconds. Returns `None`
    /// on other streets and for cached showdowns without a runout pool.
    pub fn turn_peak_work(&self) -> Option<usize> {
        if self.layout.board().len() != 4 || Showdown::applies(&self.layout) {
            return None;
        }
        let [oop, ip] = self.layout.ranges();
        let rows = oop.len() + ip.len();
        self.layout
            .nodes()
            .iter()
            .filter_map(|node| match node.kind {
                NodeKind::Chance { fanout, stride, .. } => Some(fanout * (stride + rows)),
                _ => None,
            })
            .max()
    }

    /// Quote the configured thread count.
    pub fn estimate(&self, method: impl Into<Method>) -> Result<CompactEstimate, &'static str> {
        self.estimate_for(method, self.layout.tree().spot().threads)
    }

    /// Compare another thread count without changing the spot or rebuilding the layout.
    pub fn estimate_for(
        &self,
        method: impl Into<Method>,
        threads: usize,
    ) -> Result<CompactEstimate, &'static str> {
        if !(1..=64).contains(&threads) {
            return Err("threads must be between 1 and 64");
        }
        let method = method.into();
        let size = self.sizing(threads);
        let physical = self.layout.estimate();
        let training_bytes = with_prediction(size.estimated_bytes, size.cells(), method);
        let result_bytes = self.layout.report_bytes();
        let with_reports_bytes = self.layout.with_reports(training_bytes, result_bytes);
        Ok(CompactEstimate {
            method,
            threads,
            requested: self.requested,
            storage: if self.sharing.is_some() {
                Mode::Suits
            } else {
                Mode::Physical
            },
            physical_nodes: physical.physical_nodes,
            physical_payload_bytes: method.learned_bytes(physical.payload_bytes)?,
            payload_bytes: method.learned_bytes(size.payload)?,
            training_bytes,
            with_reports_bytes,
            live_bytes: with_reports_bytes.saturating_add(result_bytes),
            result_bytes,
            limit_bytes: self.layout.tree().spot().max_memory_mb << 20,
            chance: self.chance(threads),
        })
    }

    fn chance(&self, threads: usize) -> ChanceWork {
        if self.layout.board().len() == 5 {
            return ChanceWork::River;
        }
        if Showdown::applies(&self.layout) {
            return ChanceWork::Forced;
        }
        // The walker tests the physical fanout, even for shared runouts.
        let cards = 52 - self.layout.board().len();
        let rows = self.layout.ranges().iter().map(|r| r.len()).sum();
        let mut branches = 0;
        let mut betting = 0;
        let mut parallel = 0;
        let mut largest = 0;
        let mut cards_per_branch = cards;
        for (id, node) in self.layout.nodes().iter().enumerate() {
            if let NodeKind::Chance { fanout, stride, .. } = node.kind
                && fanout == cards
            {
                if branches == 0
                    && let Some(plan) = &self.sharing
                {
                    cards_per_branch = plan.root().edges(id).len();
                }
                branches += 1;
                betting += usize::from(stride > 0);
                parallel += usize::from(walk::should_split(threads, cards, stride, rows));
                largest = largest.max(stride);
            }
        }
        let max_split_threads = (2..=64)
            .rev()
            .find(|&n| branches > 0 && walk::should_split(n, cards, largest, rows));
        ChanceWork::Runouts {
            branches,
            betting,
            cards_per_branch,
            parallel,
            max_split_threads,
        }
    }
}

impl Trainer {
    // Navigation always returns an explorable street. Reject the full cost
    // before building runouts or reserving the two baseline arrays.
    pub(crate) fn for_navigation(
        spot: Spot,
        method: Method,
        mode: Mode,
        opening: Option<crate::postflop::frequency::Update>,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let threads = spot.threads;
        let limit = spot.max_memory_mb << 20;
        let (plan, clock) = Self::prepare(spot, cancel, mode)?;
        let (name, bytes) = match opening {
            Some(update) => (
                "compact frequency solve",
                plan.frequency_bytes_with(method, update)?,
            ),
            None => (
                "compact training",
                plan.estimate(method)?.with_reports_bytes,
            ),
        };
        clock.check(cancel)?;
        if bytes > limit {
            return Err(format!(
                "{name} with reports needs {bytes} bytes, above max_memory_mb"
            ));
        }
        let size = plan.sizing(threads);
        Self::allocate(plan, clock, size, Vec::new(), cancel)
    }
}
