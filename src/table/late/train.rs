//! Chance-sampled CFR with one frozen profile per batch.
//! Each deal visits every action. The sampled law already includes chance.
//! Use opponent reach in regret and this player's reach in the average.
//! No equilibrium certificate follows from three-player self-play.

mod rule;
use super::{Coverage, Deal, Observation, Options, plan::*};
use crate::table::{
    deals::sample::{MAX_BATCH, STREAM_END},
    streets::Tree,
};
use rayon::prelude::*;
pub use rule::Rule;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Row {
    mix: [f64; 3],
    len: u8,
    pub coverage: Coverage,
}

impl Row {
    /// Average probability in public action order. Zero counterfactual
    /// support means no observations, even when this shows a uniform mix.
    pub fn strategy(&self) -> &[f64] {
        &self.mix[..self.len as usize]
    }
}

pub struct Profile {
    pub(super) plan: Plan,
    pub(super) rows: Vec<Row>,
    options: Options,
    rule: Rule,
    memory: usize,
}

impl Profile {
    pub fn tree(&self) -> &Tree {
        &self.plan.tree
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub fn rule(&self) -> Rule {
        self.rule
    }
    pub fn proposals(&self) -> Range<u64> {
        let o = self.options;
        o.start..o.start + u64::from(o.batches) * o.batch_size as u64
    }
    /// Estimated peak training storage in bytes, including worker stacks.
    pub fn training_bytes(&self) -> usize {
        self.memory
    }
    /// The node selects the acting seat and history. Pass its observation
    /// for this street. The public tree and class indices are zero based.
    pub fn lookup(&self, node: usize, key: Observation) -> Option<&Row> {
        let bs = &self.plan.branches;
        let b = &bs[bs.binary_search_by_key(&node, |x| x.node).ok()?];
        self.rows.get(b.index(key)?)
    }

    /// Retrieve a row by the acting seat's cards. Reject wrong seats, dead
    /// cards, dealt flops at a preflop node, and missing flops after the deal.
    pub fn at(
        &self,
        node: usize,
        seat: usize,
        hand: [u8; 2],
        flop: Option<[u8; 3]>,
    ) -> Option<&Row> {
        if self.tree().node(node)?.actor()? != seat {
            return None;
        }
        self.lookup(node, Observation::from_cards(hand, flop)?)
    }
}

#[derive(Default, Clone, Copy)]
struct Ledger {
    regret: [f64; 3],
    // For each action, the cumulative weighted realization plan.
    total: [f64; 3],
    accounted: f64,
    stamp: u32,
}

#[derive(Default, Clone, Copy)]
struct Delta {
    row: u32,
    regret: [f64; 3],
    counterfactual: bool,
    reached: bool,
}

fn uniform(len: usize) -> [f64; 3] {
    let mut p = [0.; 3];
    p[..len].fill(1. / len as f64);
    p
}

fn normalize(mut v: [f64; 3], len: usize) -> [f64; 3] {
    let mut sum = 0.;
    for x in &mut v[..len] {
        *x = x.max(0.);
        sum += *x;
    }
    if sum == 0. {
        return uniform(len);
    }
    for x in &mut v[..len] {
        *x /= sum;
    }
    v
}

fn visit(plan: &Plan, rows: &[Row], deal: Deal, out: &mut [Delta]) {
    let keys = keys(&deal);
    let mut flow = [[0.; 3]; NODES];
    flow[0] = [1.; 3];
    for (b, item) in plan.branches.iter().zip(out.iter_mut()) {
        let id = b.row(&keys);
        item.row = id as u32;
        let reach = flow[b.node];
        for a in 0..b.len {
            let child = &mut flow[b.first + a];
            *child = reach;
            child[b.actor] *= rows[id].mix[a];
        }
    }
    // Replace reaches by expected net ticks from the leaves upward.
    for &(leaf, net) in plan.leaves(&deal) {
        flow[leaf] = net;
    }
    for (b, item) in plan.branches.iter().zip(out).rev() {
        let reach = flow[b.node];
        let others = reach[(b.actor + 1) % 3] * reach[(b.actor + 2) % 3];
        item.counterfactual = others > 0.;
        item.reached = others > 0. && reach[b.actor] > 0.;
        let mix = rows[item.row as usize].mix;
        let mut value = [0.; 3];
        for a in 0..b.len {
            for (v, q) in value.iter_mut().zip(flow[b.first + a]) {
                *v += mix[a] * q;
            }
        }
        for a in 0..b.len {
            item.regret[a] = others * (flow[b.first + a][b.actor] - value[b.actor]);
        }
        flow[b.node] = value;
    }
}

// Between two touches the local policy is constant, but its own reach
// may change. Integrate the difference of the parent's cumulative action
// mass rather than scanning every unobserved feature in every batch.
// Predecessors are always settled first. A preflop predecessor drops
// the flop code. A seat that has never acted has reach one each round.
fn accrue(
    rule: Rule,
    bs: &[Branch],
    b: Branch,
    id: usize,
    mix: [f64; 3],
    ledger: &mut [Ledger],
    t: u32,
) {
    let reach = match b.prior {
        Some((i, a)) => {
            let prev = bs[i];
            let k = (id - b.start) % prev.rows();
            let parent = &ledger[prev.start + k];
            debug_assert_eq!(parent.stamp, t);
            parent.total[a]
        }
        None => rule.mass(t),
    };
    let s = &mut ledger[id];
    for (total, p) in s.total.iter_mut().zip(mix) {
        *total += (reach - s.accounted) * p;
    }
    s.accounted = reach;
    s.stamp = t;
}

const STACK: usize = 512 * 1024;

/// Train the 100 bb button and blinds preset. All six hands and a full board
/// are sampled without replacement. Within the preset each batch uses a
/// simultaneous linear CFR update. Training and averaging both weight the
/// first batch by 1, the second by 2 and so on. The returned profile uses
/// neither observed-action filtering nor lookahead into undealt cards.
///
/// Storage covers the main buffers, result, tree allowance and worker stacks,
/// excluding the caller, runtime and allocator overhead. Cancellation returns
/// Ok(None) and never publishes an incomplete profile.
pub fn train(o: Options, cancel: &AtomicBool) -> Result<Option<Profile>, String> {
    train_rule(Rule::Linear, o, cancel)
}

/// Compare an update rule on the same game, card stream and batch schedule
/// as [train]. All actors update together after each batch, including for
/// the clipped rules. Only the average strategy is returned. Changing the
/// rule provides no guarantee of improved three-player play.
pub fn train_rule(rule: Rule, o: Options, cancel: &AtomicBool) -> Result<Option<Profile>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if !(1..=16).contains(&o.threads)
        || !(1..=100_000).contains(&o.batches)
        || !(1..=MAX_BATCH).contains(&o.batch_size)
        || !(1..=256).contains(&o.max_memory_mb)
    {
        return Err(format!(
            "Choose 1–16 workers, 1–100000 batches of 1–{MAX_BATCH} deals, and 1–256 MiB."
        ));
    }
    let deals = u64::from(o.batches) * o.batch_size as u64;
    if deals > 20_000_000 || o.start > STREAM_END - deals {
        return Err("Use at most 20000000 deals inside the proposal stream.".into());
    }
    let plan = Plan::new()?;
    let prefix_len = rule.prefix_len(o.batches);
    let memory = 1024 * 1024
        + prefix_len * size_of::<f64>()
        + o.threads * STACK
        + plan.rows * (size_of::<Ledger>() + size_of::<Row>() + size_of::<usize>())
        + o.batch_size * DECISIONS * size_of::<Delta>();
    if memory > o.max_memory_mb * 1024 * 1024 {
        return Err(format!(
            "Training needs {} MiB. Try smaller batches or fewer workers.",
            memory.div_ceil(1024 * 1024)
        ));
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(o.threads)
        .stack_size(STACK)
        .build()
        .map_err(|e| e.to_string())?;
    let prefix = rule::discounts(prefix_len);
    let mut rows = Vec::with_capacity(plan.rows);
    for b in &plan.branches {
        rows.resize(
            rows.len() + b.rows(),
            Row {
                mix: uniform(b.len),
                len: b.len as u8,
                coverage: Coverage::default(),
            },
        );
    }
    let mut ledger = vec![Ledger::default(); plan.rows];
    let mut touched = Vec::with_capacity(plan.rows);
    let mut batch = vec![[Delta::default(); DECISIONS]; o.batch_size];
    for t in 1..=o.batches {
        let start = o.start + u64::from(t - 1) * o.batch_size as u64;
        let result: Result<(), Option<&'static str>> = pool.install(|| {
            batch
                .par_iter_mut()
                .with_min_len(8)
                .enumerate()
                .try_for_each(|(j, out)| {
                    if cancel.load(Ordering::Relaxed) {
                        return Err(None);
                    }
                    let deal = Deal::draw(o.seed, start + j as u64).map_err(Some)?;
                    visit(&plan, &rows, deal, out);
                    Ok(())
                })
        });
        if let Err(reason) = result {
            return match reason {
                Some(message) => Err(message.into()),
                None => Ok(None),
            };
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let weight = rule.weight(t) / o.batch_size as f64;
        // Proposal order is fixed, independent of which worker visited it.
        for deal in &batch {
            for (item, &b) in deal.iter().zip(&plan.branches) {
                let id = item.row as usize;
                let row = &mut rows[id];
                if ledger[id].stamp != t {
                    let slot = &mut ledger[id];
                    rule::discount(&mut slot.regret, &prefix, slot.stamp, t);
                    accrue(rule, &plan.branches, b, id, row.mix, &mut ledger, t);
                    touched.push(id);
                }
                row.coverage.dealt += 1;
                row.coverage.counterfactual += u32::from(item.counterfactual);
                row.coverage.reached += u32::from(item.reached);
                for (r, d) in ledger[id].regret.iter_mut().zip(item.regret) {
                    *r += weight * d;
                }
            }
        }
        for id in touched.drain(..) {
            if rule.clips() {
                for r in &mut ledger[id].regret {
                    *r = r.max(0.);
                }
            }
            rows[id].mix = normalize(ledger[id].regret, rows[id].len as usize);
        }
    }
    for &b in &plan.branches {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        for k in 0..b.rows() {
            let id = b.start + k;
            let row = &mut rows[id];
            if ledger[id].stamp != o.batches {
                accrue(rule, &plan.branches, b, id, row.mix, &mut ledger, o.batches);
            }
            row.mix = normalize(ledger[id].total, b.len);
        }
    }
    Ok(Some(Profile {
        plan,
        rows,
        options: o,
        rule,
        memory,
    }))
}
