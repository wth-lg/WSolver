use super::super::{
    Cell,
    plan::{Branch, STACK},
};
use super::{
    CLASSES, COMBOS, Class, Decision, MASKS, Opening, Options, Profile, Rule, SEATS,
    walk::{Lane, Layout},
};
use crate::table::{
    deals::sample::{Sample, Sampler},
    heads_up::class_index,
};
use rayon::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// A 491,520-deal starting point for studying one opening amount.
pub const EXAMPLE: Options = Options {
    seed: 42,
    start: 0,
    batches: 120,
    batch_size: 4096,
    threads: 8,
    max_memory_mb: 128,
};

/// Two opening totals and limps in a six-player cash checkdown. Larger
/// batches give late and repeated decisions more coverage on this tree.
/// A starting point for local study, without a convergence guarantee.
pub const TWO_SIZES: Options = Options {
    batches: 16,
    batch_size: 20_992,
    max_memory_mb: 192,
    ..EXAMPLE
};

impl Opening {
    /// Batched linear CFR on full-deck deals. Same samples, fixed lane
    /// boundaries, own-reach averaging and regret updates as
    /// [crate::table::sampled::solve_symmetric]. Keep pooled coverage,
    /// including support for individual suits, instead of 1,326 policies.
    /// The compact work limit is two billion node, edge and update units.
    /// Use [super::EXAMPLE] for the one-raise tree with limps.
    pub fn train(self, o: Options, cancel: &AtomicBool) -> Result<Option<Profile>, String> {
        self.train_rule(o, Rule::Linear, cancel)
    }

    /// Use one batch update rule for the entire game. All players see
    /// one frozen profile and all lanes use identical chance streams
    /// across rules. Clipping and discounting follow the full reduction.
    /// These are simultaneous chance-sampled versions of the rules.
    pub fn train_rule(
        self,
        o: Options,
        rule: Rule,
        cancel: &AtomicBool,
    ) -> Result<Option<Profile>, String> {
        Arc::new(self).train_shared(o, rule, cancel)
    }

    fn train_shared(
        self: Arc<Self>,
        o: Options,
        rule: Rule,
        cancel: &AtomicBool,
    ) -> Result<Option<Profile>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let n = self.tree.node_count();
        let leaves = self.payouts.leaves.iter().flatten().count();
        let (branches, _) = Branch::layout(&self.tree, leaves, |_| CLASSES, |_| CLASSES);
        let mut by_node = vec![usize::MAX; n];
        for (i, b) in branches.iter().enumerate() {
            by_node[b.node] = i;
        }
        let classes = std::array::from_fn(|i| class_index(i).unwrap() as u8);
        let mut next = [0u8; CLASSES];
        let bits: [u16; COMBOS] = classes.map(|h| {
            let shift = &mut next[h as usize];
            let bit = 1u16 << *shift;
            *shift += 1;
            bit
        });
        let layout = Layout {
            opening: &self,
            branches: &branches,
            by_node: &by_node,
            classes: &classes,
            bits: &bits,
            initial: None,
        };
        let sampler = Sampler::uniform(SEATS, o.seed, o.start)?;
        let Some(decisions) = layout.fit(o, rule, sampler, cancel)? else {
            return Ok(None);
        };
        Ok(Some(Profile {
            opening: self,
            options: o,
            rule,
            decisions,
            by_node,
            classes,
            bits,
        }))
    }
}

impl Profile {
    /// Start from zero regrets with the same legal tree, proposals and
    /// update schedule. Only the rule changes. The two profiles share
    /// payouts and public states, with separate policies and observations.
    pub fn train_another_rule(
        &self,
        rule: Rule,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        Arc::clone(&self.opening).train_shared(self.options, rule, cancel)
    }
}

const LIMIT: u64 = 2_000_000_000;

// Setup and update work shared across deals, followed by the cost of a deal.
fn work(batches: u32, lanes: usize, rows: usize, cells: usize, discount: bool) -> (u64, u64) {
    let updates = cells * (4 + 2 * lanes + usize::from(discount));
    let fixed = u64::from(batches) * updates as u64 + (rows * lanes + cells) as u64;
    let visits = 2 * (1 + cells / CLASSES) + 16 * SEATS + MASKS;
    (fixed, visits as u64)
}

/// Choose the same batch size across update rules. Reserve the most
/// expensive rule and all eight reduction lanes, even for smaller pools.
pub(super) fn comparison_batch(node: crate::table::Node<'_>, batches: u32, goal: usize) -> usize {
    fn dimensions(node: crate::table::Node<'_>) -> (usize, usize) {
        let children = node.choices();
        let mut rows = usize::from(node.actor().is_some());
        let mut edges = children.len();
        for (_, child) in children {
            let (r, e) = dimensions(child);
            rows += r;
            edges += e;
        }
        (rows, edges)
    }
    let (rows, edges) = dimensions(node);
    let (fixed, visits) = work(batches, 8, rows * CLASSES, edges * CLASSES, true);
    let available = LIMIT.saturating_sub(fixed) / (visits * u64::from(batches));
    (available as usize / 1024 * 1024).min(goal)
}

impl Layout<'_> {
    /// Account for all selected branches even if a strategy gives actions
    /// zero probability. Count each edge and node, the deal and winner masks,
    /// and class updates on every lane. Include both output and scratch.
    fn budget(
        &self,
        o: Options,
        rule: Rule,
        lanes: usize,
        rows: usize,
        cells: usize,
    ) -> Result<(), String> {
        let proposals = o.validate()?;
        let n = self.opening.tree.node_count();
        let (fixed, visits) = work(o.batches, lanes, rows, cells, rule.factors(1).is_some());
        let work = fixed + proposals * visits;
        if work > LIMIT {
            return Err(format!(
                "{work} compact work units exceed 2000000000. Reduce batches or deals per batch."
            ));
        }
        // Up to 4,832 nodes. Allow 1 KiB per node for prior links, tree
        // storage, per-node vectors and indices and 2 MiB for the sampler.
        let bytes = (2 << 20)
            + o.threads * STACK
            + self.opening.payout_bytes()
            + n * 1024
            + o.batch_size * size_of::<Sample>()
            + cells * size_of::<Cell>()
            + rows * size_of::<Class>()
            + lanes * Lane::bytes(rows, cells, CLASSES);
        if bytes > o.max_memory_mb << 20 {
            return Err(format!(
                "Estimated {bytes} bytes exceed the {} MiB six-seat training budget.",
                o.max_memory_mb
            ));
        }
        Ok(())
    }

    pub(super) fn fit(
        &self,
        o: Options,
        rule: Rule,
        mut sampler: Sampler,
        cancel: &AtomicBool,
    ) -> Result<Option<Vec<Decision>>, String> {
        let lanes = o.batch_size.div_ceil(64).min(8);
        let rows = self.branches.len() * CLASSES;
        let count = self.branches.iter().map(|b| b.len).sum::<usize>() * CLASSES;
        self.budget(o, rule, lanes, rows, count)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut cells = vec![Cell::default(); count];
        let mut workers: Vec<_> = (0..lanes)
            .map(|_| Lane::new(rows, count, CLASSES))
            .collect();
        for t in 1..=o.batches {
            let Some(batch) = sampler.next_batch(o.batch_size, &pool, cancel)? else {
                return Ok(None);
            };
            let deals = batch.deals;
            Cell::freeze(self.branches, &mut cells, rule.average_weight(t));
            let done = pool.install(|| {
                workers.par_iter_mut().enumerate().all(|(i, lane)| {
                    let cut = |j: usize| deals.len() * j / lanes;
                    lane.visit(self, &cells, &deals[cut(i)..cut(i + 1)], cancel)
                })
            });
            if !done || cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            reduce(&pool, &mut cells, &workers, o, rule, t);
        }
        let mut decisions = Vec::with_capacity(self.branches.len());
        for b in self.branches {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let actions = self
                .opening
                .tree
                .node(b.node)
                .unwrap()
                .choices()
                .map(|(a, _)| a)
                .collect();
            let classes = (0..CLASSES)
                .map(|h| Lane::report(&workers, &cells, b, h))
                .collect();
            decisions.push(Decision {
                node: b.node,
                actor: b.actor,
                actions,
                classes,
            });
        }
        Ok((!cancel.load(Ordering::Relaxed)).then_some(decisions))
    }
}

pub(super) fn reduce(
    pool: &rayon::ThreadPool,
    cells: &mut [Cell],
    workers: &[Lane],
    o: Options,
    rule: Rule,
    t: u32,
) {
    // A colliding proposal contributes zero regret. Scale by
    // attempts even when this batch has no accepted deals.
    let scale = rule.weight(t) / o.batch_size as f64;
    let factors = rule.factors(t);
    // Disjoint blocks reuse hot cells while reducing in lane order.
    pool.install(|| {
        cells
            .par_chunks_mut(256)
            .enumerate()
            .for_each(|(i, block)| {
                for lane in workers {
                    let first = i * 256;
                    for (c, d) in block.iter_mut().zip(&lane.delta[first..]) {
                        c.regret += scale * d;
                    }
                }
                if let Some((win, loss)) = factors {
                    for c in block {
                        c.regret *= if c.regret >= 0. { win } else { loss };
                    }
                }
            })
    });
}
