//! Fixed-board physical hands with one common profile per batch.
use super::super::{Action, COMBOS, Class, Options, Rule, Sampling, train::reduce, walk::Lane};
use super::{Deal, Plan};
use crate::table::sampled::{
    Cell,
    plan::{Branch, STACK},
};
use rayon::prelude::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// Conservative scratch, output and training work. Include every action,
/// even one the current strategy skips. Excludes allocator overhead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub bytes: usize,
    pub work: u64,
    pub decisions: usize,
    pub lanes: usize,
}

/// One strategy row per physical combo. Use [Study::hand] to exclude
/// blocked hands or hands missing from the public line.
#[derive(Debug, PartialEq)]
pub struct Decision {
    pub node: usize,
    pub actor: usize,
    pub actions: Vec<Action>,
    pub(super) hands: Vec<Class>,
}

pub struct Study {
    plan: Arc<Plan>,
    decisions: Vec<Decision>,
    pub(super) by_node: Vec<usize>,
    pub(super) branches: Vec<Branch>,
    options: Options,
    rule: Rule,
    sampling: Sampling,
    accepted: u64,
    fallback: u64,
}

impl Study {
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub fn rule(&self) -> Rule {
        self.rule
    }
    pub fn sampling(&self) -> Sampling {
        self.sampling
    }
    pub fn accepted(&self) -> u64 {
        self.accepted
    }
    /// Deals where an earlier action relied on a missing policy.
    pub fn fallback(&self) -> u64 {
        self.fallback
    }
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    pub fn decision(&self, node: usize) -> Option<&Decision> {
        self.decisions.get(*self.by_node.get(node)?)
    }
    /// Zero observed combos means no training support and a uniform fallback.
    pub fn hand(&self, node: usize, combo: u16) -> Option<&Class> {
        let d = self.decision(node)?;
        let prior = self.plan.start().prior(d.actor, combo)?;
        (prior.likelihood > 0.).then(|| &d.hands[combo as usize])
    }
}

impl Plan {
    pub(super) fn fresh(&self, seed: u64, start: u64, count: u64) -> Result<(), String> {
        let s = self.start();
        for before in std::iter::once(&s.preflop).chain(
            s.previous
                .iter()
                .flat_map(|h| &h.training)
                .map(|p| &p.options),
        ) {
            let end = before.start + u64::from(before.batches) * before.batch_size as u64;
            if seed == before.seed && start < end && before.start < start.saturating_add(count) {
                return Err("Use fresh deals after earlier training.".into());
            }
        }
        Ok(())
    }

    /// Fixed proposal range away from the built-in preflop examples.
    /// Broad trees have fewer batches. All six methods use the same cards.
    pub fn options(&self) -> Options {
        Self::defaults(self.tree().node_count(), self.start().community().len() - 3)
    }

    pub(super) fn defaults(nodes: usize, index: usize) -> Options {
        let batches = match nodes {
            0..=64 => 80,
            65..=192 => 48,
            193..=400 => 32,
            401..=768 => 16,
            _ => 12,
        };
        Options {
            seed: 42,
            start: 150_000_000 + 20_000_000 * index as u64,
            batches,
            batch_size: 32_768,
            threads: 8,
            max_memory_mb: 256,
        }
    }

    pub fn estimate(&self, o: Options) -> Result<Estimate, String> {
        let count = o.validate()?;
        self.fresh(o.seed, o.start, count)?;
        let lanes = o.batch_size.div_ceil(64).min(8);
        let n = self.tree().node_count();
        let decisions = self.payouts.leaves.iter().filter(|x| x.is_none()).count();
        let rows = decisions * COMBOS;
        let cells = (n - 1) * COMBOS;
        let bytes = (3 << 20)
            + self.start().previous.as_ref().map_or(0, |h| h.bytes())
            + n * 1024
            + self.payout_bytes()
            + o.threads * STACK
            + o.batch_size * size_of::<Deal>()
            + cells * size_of::<Cell>()
            + rows * size_of::<Class>()
            + lanes * Lane::bytes(rows, cells, COMBOS);
        let work = u64::from(o.batches) * (cells * (5 + 2 * lanes)) as u64
            + (rows * lanes + cells) as u64
            + count * (2 * n + 192) as u64;
        if bytes > o.max_memory_mb << 20 {
            return Err(format!(
                "{bytes} bytes exceed the {} MiB training limit. Try fewer bet sizes.",
                o.max_memory_mb
            ));
        }
        if work > 2_000_000_000 {
            return Err(format!(
                "{work} training work units exceed 2000000000. Reduce batches or deals."
            ));
        }
        Ok(Estimate {
            bytes,
            work,
            decisions,
            lanes,
        })
    }

    /// Train the selected street conditional on *all* earlier actions.
    /// Other seats' hidden cards and future board cards only affect payoffs.
    pub fn train(
        self: Arc<Self>,
        o: Options,
        rule: Rule,
        sampling: Sampling,
        cancel: &AtomicBool,
    ) -> Result<Option<Study>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let e = self.estimate(o)?;
        let n = self.tree().node_count();
        let (branches, _) = Branch::from_children(
            n,
            0,
            n - e.decisions,
            |_| COMBOS,
            |_| COMBOS,
            |i| {
                let node = self.tree().node(i).unwrap();
                let actor = node.actor()?;
                let mut choices = node.choices();
                let len = choices.len();
                Some((actor, choices.next().unwrap().1.index(), len))
            },
        );
        let mut by_node = vec![usize::MAX; n];
        for (i, b) in branches.iter().enumerate() {
            by_node[b.node] = i;
        }
        let mut chance = self.start().chance(o.seed, o.start, sampling, None)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut cells = vec![Cell::default(); (n - 1) * COMBOS];
        let mut workers: Vec<_> = (0..e.lanes)
            .map(|_| Lane::new(e.decisions * COMBOS, cells.len(), COMBOS))
            .collect();
        let (mut accepted, mut fallback) = (0, 0);
        for t in 1..=o.batches {
            let Some(deals) =
                chance.for_payouts(o.batch_size, &pool, cancel, self.start().live_mask())?
            else {
                return Ok(None);
            };
            accepted += deals.len() as u64;
            fallback += deals.iter().filter(|d| d.fallback != 0).count() as u64;
            Cell::freeze(&branches, &mut cells, rule.average_weight(t));
            let ok = pool.install(|| {
                workers.par_iter_mut().enumerate().all(|(i, lane)| {
                    let cut = |i: usize| i * deals.len() / e.lanes;
                    lane.flop(
                        &self,
                        &branches,
                        &by_node,
                        &cells,
                        &deals[cut(i)..cut(i + 1)],
                        cancel,
                    )
                })
            });
            if !ok || cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            reduce(&pool, &mut cells, &workers, o, rule, t);
        }
        if accepted == 0 {
            return Err("No matching deals. Try a different board, line or more samples.".into());
        }
        let mut decisions = Vec::with_capacity(e.decisions);
        for b in &branches {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let actions = self
                .tree()
                .node(b.node)
                .unwrap()
                .choices()
                .map(|(a, _)| a)
                .collect();
            let hands = (0..COMBOS)
                .map(|h| Lane::report(&workers, &cells, b, h))
                .collect();
            decisions.push(Decision {
                node: b.node,
                actor: b.actor,
                actions,
                hands,
            });
        }
        Ok((!cancel.load(Ordering::Relaxed)).then_some(Study {
            plan: self,
            decisions,
            by_node,
            branches,
            options: o,
            rule,
            sampling,
            accepted,
            fallback,
        }))
    }
}
