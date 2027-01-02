//! Bound the retained training arrays before allocating them. Each
//! actor needs the same number of independent draws per batch. The
//! final odd actor uses a different free seat as a partner only.

use super::{Algorithm, Board, COMBOS};
use crate::table::streets::Node;

pub(super) const STACK: usize = 2 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub batches: u32,
    /// Independent draws per player in one frozen profile.
    pub draws: usize,
    pub rule: Algorithm,
    pub threads: usize,
    /// Training payload and worker stacks. Excludes the existing
    /// board, system and allocator overhead.
    pub max_memory_mb: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Task {
    pub pair: [usize; 2],
    /// Update the second player as well as the first.
    pub both: bool,
    pub proposal: u64,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub(super) actors: Vec<usize>,
    pub(super) config: Config,
    pub(super) start: u64,
    /// Peak workers after accounting for available parallel tasks
    /// and memory. Smaller limits change only the execution schedule.
    pub workers: usize,
    pub reserved_bytes: usize,
}

fn depth(node: Node<'_>) -> usize {
    node.choices()
        .map(|(_, child)| depth(child) + 1)
        .max()
        .unwrap_or(0)
}

impl Config {
    pub(super) fn check_limits(self) -> Result<(), &'static str> {
        if !(1..=100000).contains(&self.batches)
            || !(1..=256).contains(&self.draws)
            || !(1..=16).contains(&self.threads)
            || !(8..=crate::MAX_SOLVE_MIB).contains(&self.max_memory_mb)
        {
            return Err(if crate::MAX_SOLVE_MIB == 8192 {
                "Use 1–100000 batches, 1–256 draws, 1–16 workers and 8–8192 MiB."
            } else {
                "Use 1–100000 batches, 1–256 draws, 1–16 workers and 8–2048 MiB."
            });
        }
        Ok(())
    }
}

impl Board {
    pub(super) fn scratch_len(&self) -> usize {
        (2 * depth(self.tree.root()) + 1) * COMBOS
    }

    pub fn plan(&self, config: Config) -> Result<Plan, &'static str> {
        self.plan_at(config, 0)
    }

    /// Reserve an explicit offset within this street's sampling interval.
    /// Keep earlier decisions and private ranges fixed across repetitions.
    pub fn plan_at(&self, config: Config, offset: u64) -> Result<Plan, &'static str> {
        config.check_limits()?;
        let mut actors = Vec::new();
        for i in 0..self.tree.node_count() {
            if let Some(s) = self.tree.node(i).unwrap().actor()
                && !actors.contains(&s)
            {
                actors.push(s);
            }
        }
        if actors.len() < 2 {
            return Err("At least two players must have a decision on this street.");
        }
        let tasks = config.draws * actors.len().div_ceil(2);
        let count = u64::from(config.batches) * tasks as u64;
        let start = self.proposals().start.saturating_add(offset);
        if start
            .checked_add(count)
            .is_none_or(|end| end > self.proposals().end)
        {
            return Err("Use fewer draws or batches to stay within the training stream.");
        }
        let bytes = self.policy_bytes();
        // Current policy, regret memory, accumulated strategies and
        // ordered reduction. One MiB more for the range sampler and
        // shared indices. Each worker needs changes, recursive vectors,
        // rank scratch and its stack.
        let fixed = 4 * bytes + (1 << 20);
        let lane = bytes + self.scratch_len() * size_of::<f64>() + STACK + (128 << 10);
        let slots = (config.max_memory_mb << 20).saturating_sub(fixed) / lane;
        let distinct = if self.exact_river() { 1 } else { tasks };
        let workers = config.threads.min(distinct).min(slots);
        if workers == 0 {
            return Err("Reduce the number of bet sizes or raise the memory limit for this board.");
        }
        Ok(Plan {
            actors,
            config,
            start,
            workers,
            reserved_bytes: fixed + workers * lane,
        })
    }
}

impl Plan {
    pub fn actors(&self) -> &[usize] {
        &self.actors
    }
    pub fn config(&self) -> Config {
        self.config
    }
    pub fn per_batch(&self) -> usize {
        self.actors.len().div_ceil(2) * self.config.draws
    }
    pub fn start(&self) -> u64 {
        self.start
    }
    pub fn end(&self) -> u64 {
        self.start + u64::from(self.config.batches) * self.per_batch() as u64
    }
    /// Zero-based task number within a zero-based training batch.
    pub fn task(&self, batch: u32, index: usize) -> Option<Task> {
        if batch >= self.config.batches || index >= self.per_batch() {
            return None;
        }
        let n = self.actors.len();
        let i = 2 * (index % n.div_ceil(2));
        Some(Task {
            pair: [self.actors[i], self.actors[(i + 1) % n]],
            both: i + 1 < n,
            proposal: self.start + u64::from(batch) * self.per_batch() as u64 + index as u64,
        })
    }
}
