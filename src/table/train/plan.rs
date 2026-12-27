use super::{Cell, Decision, Flow, Hand, Job, Limits, Table, Tree, prizes::Prizes};
use crate::table::{MAX_SEATS, deals::Deal};
use chop_solver::equity::COMBOS;
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

pub(super) const STACK: usize = 512 * 1024;

pub(super) struct Branch {
    pub node: usize,
    pub seat: usize,
    pub first: usize,
    pub len: usize,
    /// First action within a single hand's regret and strategy arrays.
    pub column: usize,
}

pub(super) struct World {
    pub probability: f64,
    pub base: [usize; MAX_SEATS],
}

pub(super) struct Plan {
    pub branches: Vec<Branch>,
    pub leaves: Vec<usize>,
    pub worlds: Vec<World>,
    pub payoff: Vec<f64>,
    pub seats: usize,
}

pub(super) struct Shape {
    pub lanes: usize,
    count: Vec<[usize; COMBOS]>,
    width: [usize; MAX_SEATS],
    hands: usize,
    leaves: usize,
}

// Bounds of the two immutable inputs (at most 2^18 nodes, 2^16 deals,
// 2^20 orders, nine seats) and iteration limit keep all estimates within u128.
// Narrow products to usize only after checking the additional storage cap.
pub(super) fn check(tree: &Tree, table: &Table, o: Limits, prizes: bool) -> Result<Shape, String> {
    if !(1..=16).contains(&o.threads)
        || !(1..=100_000).contains(&o.max_iterations)
        || !(1..=256).contains(&o.max_memory_mb)
        || o.target.is_some_and(|v| !v.is_finite() || v < 0.)
    {
        return Err(
            "use 1–16 workers, 1–100000 iterations, 1–256 MiB and a finite nonnegative target"
                .into(),
        );
    }
    let seats = table.seats();
    if tree.root().bets().len() != seats {
        return Err("seat counts differ between tree and deals".into());
    }
    let mut count = vec![[0; COMBOS]; seats];
    for deal in table.deals() {
        for (row, &combo) in count.iter_mut().zip(deal.combos) {
            row[combo as usize] += 1;
        }
    }
    let live: Vec<_> = count
        .iter()
        .map(|row| row.iter().filter(|&&n| n != 0).count())
        .collect();
    let hands = live.iter().sum::<usize>();
    let mut width = [0; MAX_SEATS];
    let mut leaves = 0;
    let mut rows = 0u128;
    for i in 0..tree.node_count() {
        let node = tree.node(i).unwrap();
        if let Some(actor) = node.actor() {
            width[actor] += node.choices().len();
            rows += live[actor] as u128;
        } else {
            leaves += 1;
        }
    }
    let cells = live
        .iter()
        .zip(width)
        .map(|(&h, w)| h as u128 * w as u128)
        .sum::<u128>();
    let (n, d, s, h, l) = (
        tree.node_count() as u128,
        table.deals().len() as u128,
        seats as u128,
        hands as u128,
        leaves as u128,
    );
    let t = o.max_iterations as u128;
    let sweeps = if l == n {
        1 // forced posts close betting
    } else if o.target.is_some() {
        t + t.div_ceil(32)
    } else {
        t + 1
    };
    // Count settlement seat pairs, forward deal visits, and per-hand scans.
    let orders = l * table.outcome_count() as u128;
    // At most s seat visits per ICM subset, including the pre-deal field.
    let icm = if prizes {
        (orders + 1) * s * (1 << s)
    } else {
        0
    };
    let work = orders * s * s + icm + sweeps * n * (d * s + 3 * h);
    if work > 500_000_000 {
        return Err(format!(
            "{work} work units exceed 500000000. Reduce the tree, ranges or iterations."
        ));
    }
    let workers = o.threads as u128;
    // Avoid scheduling more hand batches than the forward pass can use.
    let lanes = (n * d * s).div_ceil(2048).min(workers).min(h);
    let scratch = workers * STACK as u128 + lanes * n * size_of::<Flow>() as u128;
    let chance = l * d * s * 8 + d * ((size_of::<World>() + size_of::<Deal>()) as u128 + s * 8);
    // Each cell has a policy and two reported f64 values. Allow for
    // per-vector overhead, the combo map, and small fixed buffers.
    // Per worker, at most 512 subset masses, nine finish rows and small vectors.
    let fields = if prizes { workers * 16 * 1024 } else { 0 };
    let bytes = scratch
        + fields
        + chance
        + cells * (size_of::<Cell>() as u128 + 24)
        + h * (size_of::<Job>() as u128 + 128)
        + rows * (size_of::<Hand>() as u128 + 128)
        + n * ((size_of::<Branch>() + size_of::<Decision>()) as u128 + 128)
        + 256 * 1024;
    if bytes > (o.max_memory_mb as u128) << 20 {
        return Err(format!(
            "estimated {bytes} bytes exceed the {} MiB trainer budget",
            o.max_memory_mb
        ));
    }
    Ok(Shape {
        lanes: lanes as usize,
        count,
        width,
        hands,
        leaves,
    })
}

impl Plan {
    // Err(None) signals cancellation. Preserve any ICM validation error.
    pub fn new(
        tree: &Tree,
        table: &Table,
        mut shape: Shape,
        prizes: Option<&Prizes>,
        cancel: &AtomicBool,
    ) -> Result<(Self, Vec<Job>), Option<String>> {
        let seats = table.seats();
        let mut branches = Vec::with_capacity(tree.node_count() - shape.leaves);
        let mut leaves = Vec::with_capacity(shape.leaves);
        let mut columns = [0; MAX_SEATS];
        for i in 0..tree.node_count() {
            let node = tree.node(i).unwrap();
            if let Some(seat) = node.actor() {
                let mut actions = node.choices();
                let len = actions.len();
                let first = actions.next().unwrap().1.index();
                branches.push(Branch {
                    node: i,
                    seat,
                    first,
                    len,
                    column: columns[seat],
                });
                columns[seat] += len;
            } else {
                leaves.push(i);
            }
        }

        // Replace counts by compact job indices, in seat then native combo order.
        let mut jobs = Vec::with_capacity(shape.hands);
        let mut base = 0;
        for (seat, counts) in shape.count.iter_mut().enumerate() {
            for (combo, count) in counts.iter_mut().enumerate() {
                if *count == 0 {
                    continue;
                }
                jobs.push(Job {
                    seat,
                    combo: combo as u16,
                    base,
                    deals: Vec::with_capacity(*count),
                    cells: vec![Cell::default(); shape.width[seat]],
                    value: Default::default(),
                });
                *count = jobs.len() - 1;
                base += shape.width[seat];
            }
        }
        let deals: Vec<_> = table.deals().collect();
        let mut worlds = Vec::with_capacity(deals.len());
        for (id, deal) in deals.iter().enumerate() {
            let mut world = World {
                probability: deal.probability,
                base: [0; MAX_SEATS],
            };
            for (seat, &combo) in deal.combos.iter().enumerate() {
                let job = &mut jobs[shape.count[seat][combo as usize]];
                job.deals.push(id);
                world.base[seat] = job.base;
            }
            worlds.push(world);
        }

        // Price nonlinear outcomes before averaging. Linear games retain the
        // exact integer chip-board products (at most 9 * u32::MAX * C(48,5)).
        let per_tick = prizes.and_then(|p| p.per_tick(tree));
        let nonlinear = prizes.filter(|_| per_tick.is_none());
        let mut payoff = vec![0.; worlds.len() * leaves.len() * seats];
        payoff
            .par_chunks_mut(seats)
            .enumerate()
            .try_for_each(|(i, values)| {
                let node = tree.node(leaves[i % leaves.len()]).unwrap();
                let deal = deals[i / leaves.len()];
                let mut net = [0i64; MAX_SEATS];
                let mut boards = 0;
                for (k, order) in deal.outcomes.iter().enumerate() {
                    if k % 128 == 0 && cancel.load(Ordering::Relaxed) {
                        return Err(None);
                    }
                    let paid = node
                        .settle(order.ranks())
                        .expect("validated terminal and seat count");
                    boards += order.boards;
                    if let Some(p) = nonlinear {
                        p.accumulate(tree, &paid, order.boards, values)?;
                    } else {
                        for (sum, v) in net[..seats].iter_mut().zip(paid.net) {
                            *sum += v * i64::from(order.boards);
                        }
                    }
                }
                for (v, sum) in values.iter_mut().zip(net) {
                    let total = if nonlinear.is_some() { *v } else { sum as f64 };
                    *v = total / f64::from(boards);
                    if let Some(rate) = per_tick {
                        *v *= rate;
                    }
                }
                Ok(())
            })?;
        Ok((
            Self {
                branches,
                leaves,
                worlds,
                payoff,
                seats,
            },
            jobs,
        ))
    }

    pub fn report(
        &self,
        tree: &Tree,
        jobs: &[Job],
        policy: &[f64],
        cancel: &AtomicBool,
    ) -> Option<Vec<Decision>> {
        let mut decisions = Vec::with_capacity(self.branches.len());
        for b in &self.branches {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let actions = tree
                .node(b.node)
                .unwrap()
                .choices()
                .map(|(a, _)| a)
                .collect();
            let hands = jobs
                .iter()
                .filter(|job| job.seat == b.seat)
                .map(|job| {
                    let cells = &job.cells[b.column..b.column + b.len];
                    let cf = cells[0].mass;
                    let start = job.base + b.column;
                    Hand {
                        combo: job.combo,
                        own_reach: cells[0].own,
                        counterfactual_reach: cf,
                        strategy: policy[start..start + b.len].to_vec(),
                        action_ev: (cf > 0.).then(|| cells.iter().map(|c| c.ev / cf).collect()),
                    }
                })
                .collect();
            decisions.push(Decision {
                node: b.node,
                actor: b.seat,
                actions,
                hands,
            });
        }
        Some(decisions)
    }
}
