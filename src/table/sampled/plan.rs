use super::{
    Action, Cell, Coverage, Dealing, Decision, Hand, Lane, Options, Tree, chart, evaluate,
};
use crate::table::heads_up::{CLASSES, class_index};
use crate::table::{MAX_SEATS, deals::sample::Sample};
use chop_solver::equity::COMBOS;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const STACK: usize = 512 * 1024;

// For a prior action, the cell for private hand h is offset + h * stride.
type Previous = Option<(usize, usize)>;

#[derive(Clone, Copy)]
pub(super) enum Task {
    Train(Options, Dealing),
    Evaluate(evaluate::Options, bool),
    Chart(chart::Options, usize),
    LookupChart(chart::Options, usize),
}

pub(super) struct Branch {
    pub node: usize,
    pub actor: usize,
    pub first: usize,
    pub len: usize,
    // Number of policy rows. The coverage offset always counts physical hands.
    pub hands: usize,
    pub row: usize,
    pub start: usize,
    pub previous: Previous,
}

pub(super) struct Plan<'a> {
    pub tree: &'a Tree,
    pub branches: Vec<Branch>,
    pub leaves: Vec<usize>,
    pub local: Vec<[usize; COMBOS]>,
    pub classes: Option<[u8; COMBOS]>,
    pub cells: usize,
    pub rows: usize,
    pub lanes: usize,
}

impl<'a> Plan<'a> {
    pub fn new(tree: &'a Tree, ranges: &[Vec<(u16, f32)>], task: Task) -> Result<Self, String> {
        // Bounds before products: 2^18 nodes, 1326 hands per seat, 9 seats,
        // 2^16 proposals per batch, 100000 batches. Count all leaves even
        // when folded out. Each internal edge needs one cell per actor hand.
        let shared = matches!(
            task,
            Task::Train(_, Dealing::SharedSuits) | Task::Evaluate(_, true)
        );
        let policies = |actor: usize| if shared { CLASSES } else { ranges[actor].len() };
        let mut rows = 0u64;
        let mut cells = 0u64;
        let mut output = 0u64;
        let mut leaves = 0u64;
        for i in 0..tree.node_count() {
            let node = tree.node(i).unwrap();
            if let Some(actor) = node.actor() {
                let hands = ranges[actor].len() as u64;
                rows += hands;
                let actions = node.choices().len() as u64;
                cells += policies(actor) as u64 * actions;
                output += hands * actions;
            } else {
                leaves += 1;
            }
        }
        let n = tree.node_count() as u64;
        let s = ranges.len() as u64;
        let (batch, threads, mb) = match task {
            Task::Train(o, _) => (o.batch_size, o.threads, o.max_memory_mb),
            Task::Chart(o, _) | Task::LookupChart(o, _) => {
                (evaluate::BLOCK, o.threads, o.max_memory_mb)
            }
            Task::Evaluate(o, _) => (evaluate::BLOCK, o.threads, o.max_memory_mb),
        };
        let batch = batch as u64;
        let lanes = batch.div_ceil(64).min(8);
        // Include sampling, tree visits and side pots for every proposal.
        let visits = s * (16 + 2 * n + leaves * s);
        let (work, scratch) = match task {
            Task::Train(o, _) => (
                u64::from(o.batches) * (batch * visits + cells * (4 + 2 * lanes))
                    + if shared { rows * lanes + output } else { 0 },
                cells * size_of::<Cell>() as u64
                    + output * size_of::<f64>() as u64
                    + rows * (size_of::<Hand>() + 32) as u64
                    + lanes
                        * (n * size_of::<[f64; MAX_SEATS]>() as u64
                            + cells * 8
                            + rows * size_of::<Coverage>() as u64),
            ),
            Task::Chart(o, node) | Task::LookupChart(o, node) => {
                let target = tree.node(node).expect("checked chart decision");
                let hands = ranges[target.actor().unwrap()].len() as u64;
                let lookup = matches!(task, Task::LookupChart(..));
                let (work, bytes) = chart::budget(target, o, hands, lookup);
                (
                    work + cells + rows + n,
                    bytes + n * size_of::<usize>() as u64,
                )
            }
            Task::Evaluate(o, _) => {
                let hands = (0..ranges.len()).map(|i| policies(i) as u64).sum::<u64>();
                // Each lane aggregates by hand and leaf. Test scratch holds
                // paired values per seat. Count both phases conservatively.
                let work = (u64::from(o.fit) + u64::from(o.test)) * (visits + n * s)
                    + hands * n * (lanes + 2)
                    + output
                    + if shared { rows * (lanes + 2) } else { 0 };
                let bytes = rows * size_of::<evaluate::Choice>() as u64
                    + n * 8
                    + batch * MAX_SEATS as u64 * 16
                    + lanes * (hands * leaves * 8 + rows * 4 + n * MAX_SEATS as u64 * 24);
                (work, bytes)
            }
        };
        if work > 2_000_000_000 {
            return Err(format!(
                "{work} work units exceed 2000000000. Reduce the tree, ranges or batch budget."
            ));
        }
        // Reserve 1 MiB for the sampler's ticket tables, native combo maps,
        // range strings and small buffers (at most 9 x 1326 combos, 16 KiB
        // text per seat). Include staging, scratch and output together.
        let bytes = (1 << 20)
            + threads as u64 * STACK as u64
            + batch * size_of::<Sample>() as u64
            + n * (size_of::<[Previous; MAX_SEATS]>()
                + size_of::<Branch>()
                + size_of::<usize>()
                + size_of::<Decision>()
                + size_of::<Action>()
                + 64) as u64
            + scratch;
        if bytes > (mb as u64) << 20 {
            let phase = match task {
                Task::Train(..) => "training",
                Task::Evaluate(..) => "evaluation",
                Task::Chart(..) | Task::LookupChart(..) => "chart",
            };
            return Err(format!(
                "Estimated {bytes} bytes exceed the {mb} MiB {phase} budget."
            ));
        }

        let mut local = vec![[0; COMBOS]; ranges.len()];
        for (map, range) in local.iter_mut().zip(ranges) {
            for (h, &(combo, _)) in range.iter().enumerate() {
                map[combo as usize] = h;
            }
        }
        let (branches, leaves) =
            Branch::layout(tree, leaves as usize, policies, |actor| ranges[actor].len());
        let plan = Self {
            tree,
            classes: shared.then(|| std::array::from_fn(|id| class_index(id).unwrap() as u8)),
            local,
            cells: cells as usize,
            rows: rows as usize,
            lanes: lanes as usize,
            branches,
            leaves,
        };
        Ok(plan)
    }

    pub fn policy_ids(&self, deal: &Sample, physical: [usize; MAX_SEATS]) -> [usize; MAX_SEATS] {
        let Some(ids) = &self.classes else {
            return physical;
        };
        let mut policy = [0; MAX_SEATS];
        for (seat, &combo) in deal.combos().iter().enumerate() {
            policy[seat] = ids[combo as usize] as usize;
        }
        policy
    }

    pub fn report(
        &self,
        ranges: &[Vec<(u16, f32)>],
        cells: &[Cell],
        lanes: &[Lane],
        cancel: &AtomicBool,
    ) -> Option<Vec<Decision>> {
        let mut decisions = Vec::with_capacity(self.branches.len());
        for b in &self.branches {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let actions = self.tree.node(b.node)?.choices().map(|(a, _)| a).collect();
            let mut hands = Vec::with_capacity(ranges[b.actor].len());
            let mut seen = [false; CLASSES];
            if let Some(classes) = &self.classes {
                for (h, &(id, _)) in ranges[b.actor].iter().enumerate() {
                    seen[classes[id as usize] as usize] |= lanes
                        .iter()
                        .any(|lane| lane.coverage[b.row + h].counterfactual > 0);
                }
            }
            for (h, &(combo, _)) in ranges[b.actor].iter().enumerate() {
                let mut coverage = Coverage::default();
                for lane in lanes {
                    let c = lane.coverage[b.row + h];
                    coverage.dealt += c.dealt;
                    coverage.counterfactual += c.counterfactual;
                    coverage.reached += c.reached;
                }
                let (policy, policy_trained) = if let Some(classes) = &self.classes {
                    let class = classes[combo as usize] as usize;
                    (class, seen[class])
                } else {
                    (h, coverage.counterfactual > 0)
                };
                let start = b.start + policy * b.len;
                let row = &cells[start..start + b.len];
                let sum: f64 = row.iter().map(|c| c.sum).sum();
                let strategy = if !policy_trained {
                    vec![1. / b.len as f64; b.len]
                } else {
                    row.iter().map(|c| c.sum / sum).collect()
                };
                hands.push(Hand {
                    combo,
                    coverage,
                    policy_trained,
                    strategy,
                });
            }
            decisions.push(Decision {
                node: b.node,
                actor: b.actor,
                actions,
                hands,
            });
        }
        Some(decisions)
    }
}

impl Branch {
    // The policy can pool suit-equivalent hands while coverage still
    // counts every physical pair. Each column remembers the last action
    // by the same player, including a limp before facing a raise.
    pub(super) fn layout(
        tree: &Tree,
        leaves: usize,
        policies: impl Fn(usize) -> usize,
        coverage: impl Fn(usize) -> usize,
    ) -> (Vec<Self>, Vec<usize>) {
        Self::below(tree, 0, leaves, policies, coverage)
    }

    // Keep original node IDs but restart each player's realization
    // sequence at root. Only descendants receive a history.
    pub(super) fn below(
        tree: &Tree,
        root: usize,
        leaves: usize,
        policies: impl Fn(usize) -> usize,
        coverage: impl Fn(usize) -> usize,
    ) -> (Vec<Self>, Vec<usize>) {
        Self::from_children(tree.node_count(), root, leaves, policies, coverage, |i| {
            let node = tree.node(i).unwrap();
            let actor = node.actor()?;
            let mut choices = node.choices();
            let len = choices.len();
            Some((actor, choices.next().unwrap().1.index(), len))
        })
    }

    // Parents precede their children, whose entries are contiguous.
    // The callback returns (actor, first child, number of children).
    pub(super) fn from_children(
        nodes: usize,
        root: usize,
        leaves: usize,
        policies: impl Fn(usize) -> usize,
        coverage: impl Fn(usize) -> usize,
        children: impl Fn(usize) -> Option<(usize, usize, usize)>,
    ) -> (Vec<Self>, Vec<usize>) {
        let mut branches = Vec::with_capacity(nodes - leaves);
        let mut terminals = Vec::with_capacity(leaves);
        let mut prior = vec![[None; MAX_SEATS]; nodes];
        let mut included = vec![false; nodes];
        included[root] = true;
        let (mut row, mut start) = (0, 0);
        for i in root..nodes {
            if !included[i] {
                continue;
            }
            let Some((actor, first, len)) = children(i) else {
                terminals.push(i);
                continue;
            };
            let hands = policies(actor);
            let history = prior[i];
            for a in 0..len {
                included[first + a] = true;
                prior[first + a] = history;
                prior[first + a][actor] = Some((start + a, len));
            }
            branches.push(Branch {
                node: i,
                actor,
                first,
                len,
                hands,
                row,
                start,
                previous: history[actor],
            });
            row += coverage(actor);
            start += hands * len;
        }

        (branches, terminals)
    }
}
