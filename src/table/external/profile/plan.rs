use super::{Book, Branch, Game, Options, Position, STACK, Sample, Trace, Visit};

/// Allocation bounds checked before the first deal. The sparse table may
/// still fill up. A fit never evicts earlier decisions to make room.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// Principal buffers and worker stacks, excluding allocator and runtime overhead.
    pub reserved_bytes: usize,
    /// Upper limit on distinct (public position, starting class) keys.
    /// The word budget can fill sooner with long histories or many actions.
    pub max_rows: usize,
    /// Total preflop proposals in this fit.
    pub deals: u64,
    pub(super) bytes: usize,
    pub(super) prefix: usize,
    pub(super) capacity: usize,
    pub(super) lanes: usize,
}

impl Plan {
    pub fn new(game: &Game, o: Options) -> Result<Self, String> {
        let root = Position::new(game)?;
        if root.actor().is_none() {
            return Err("No decisions remain after the posts.".into());
        }
        if !(1..=16).contains(&o.threads)
            || !(1..=100000).contains(&o.batches)
            || !(1..=8192).contains(&o.batch_size)
            || !(8..=crate::MAX_SOLVE_MIB).contains(&o.max_memory_mb)
        {
            return Err(format!(
                "Use 1–16 workers, 1–100000 batches, 1–8192 deals per batch and 8–{} MiB.",
                crate::MAX_SOLVE_MIB
            ));
        }
        let count = u64::from(o.batches) * o.batch_size as u64;
        if count > 20_000_000 || o.start > (1 << 31) - count {
            return Err(
                "Use up to 20 million deals ending within the first 2^31 positions.".into(),
            );
        }
        let seats = game.stacks.len();
        let lanes = o.batch_size.div_ceil(128).min(8);
        let capacity = (o.batch_size.div_ceil(lanes) * seats * 12).clamp(1024, 262144);
        // Include all 1,326 combinations per seat retained by the sampler
        // and scratch space for parsing its one unrestricted starting range.
        // Allow a second range copy, integer ticket boundaries, ratios
        // and per-deal corrections for solves with a fixed prefix.
        let ranges = seats * 1326 * 64 + (256 << 10) + o.batch_size * size_of::<f64>();
        let buffers = ranges
            + STACK * o.threads
            + o.batch_size * size_of::<Sample>()
            + capacity * size_of::<u32>()
            + lanes * (size_of::<Trace>() + capacity * size_of::<Visit>())
            + o.rule.prefix_len(o.batches) * size_of::<f64>();
        let free = (o.max_memory_mb << 20)
            .checked_sub(buffers)
            .ok_or("Reduce the batch size or allow more training memory.")?;
        let prefix = if free >= 64 << 20 && count >= 4096 {
            4096
        } else {
            0
        };
        let cache = prefix * size_of::<Branch>();
        let bytes = free - cache;
        let (max_rows, _, table) = Book::layout(bytes)?;
        Ok(Self {
            reserved_bytes: buffers + table + cache,
            prefix,
            max_rows,
            deals: count,
            lanes,
            capacity,
            bytes,
        })
    }
}

/// A completed batch, reported by the coordinating thread. A visit
/// counts one traverser's counterfactual update at one public position.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    pub batch: u32,
    /// Proposals, including any collisions on earlier fixed ranges.
    pub deals: u64,
    /// Disjoint assignments of all seats' cards.
    pub accepted: u64,
    /// Effective count from the deal weights. Does not measure convergence.
    pub effective: f64,
    pub rows: usize,
    pub visits: u64,
}
