use crate::three::physical::{Scan, Storage};
mod forced;
mod parallel;
pub(super) mod prices;
pub(super) mod query;
mod restricted;
mod river;

use super::{Board, Cards, Game, Profile, check, layout::Map};
use crate::three::Values;
use std::sync::atomic::AtomicBool;

impl<T: Storage> Profile<T> {
    /// Includes the retained game, fixed profile and traversal buffers.
    pub fn evaluation_bytes(&self) -> usize {
        self.game.profile_bytes()
            + Sweep::new(&self.game, &AtomicBool::new(false)).workspace_bytes()
    }

    /// Expected net ticks and the best permitted reply for each player.
    /// A replying player must honor their own fixed action probabilities.
    /// Opponents keep their full policies, including on unplayed lines. A
    /// player can react to their own hand and the public history alone.
    /// There is no equilibrium guarantee in a three-player game.
    pub fn evaluate(&self, memory_mib: usize, cancel: &AtomicBool) -> Result<[Values; 3], String> {
        self.evaluate_with_workers(1, memory_mib, cancel)
    }

    /// Independently free each responding seat. The other two keep their
    /// original policy, including their locks. This prices a deviation
    /// outside the restricted game and is never used to stop training.
    pub fn evaluate_unlocked(
        &self,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<[Values; 3], String> {
        self.evaluate_unlocked_with_workers(1, memory_mib, cancel)
    }

    /// As [Self::evaluate], using at most the requested number of workers.
    /// See [Self::evaluation_cost] for the pool that fits.
    pub fn evaluate_with_workers(
        &self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<[Values; 3], String> {
        self.responses(workers, memory_mib, cancel, true)
    }

    /// As [Self::evaluate_unlocked], retaining the same summation order.
    pub fn evaluate_unlocked_with_workers(
        &self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<[Values; 3], String> {
        self.responses(workers, memory_mib, cancel, false)
    }

    fn responses(
        &self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
        respect: bool,
    ) -> Result<[Values; 3], String> {
        check(cancel)?;
        let cost = self.evaluation_cost(workers, memory_mib)?;
        check(cancel)?;
        let sweep = Sweep::with_workers(&self.game, cancel, cost.workers)?;
        let mut work = sweep.workspace();
        sweep.install(|| {
            if respect {
                sweep.run(self.policy(), &mut work)
            } else {
                sweep.plain(self.policy(), &mut work)
            }
        })?;
        Ok(sweep.values(&work))
    }
}

// The same walk can either measure both policy and best reply or retain
// action values for one simultaneous regret update.
pub(super) trait Play: Sized + Send {
    const LEARN: bool;
    fn split(self, n: usize) -> (Self, Self);
    fn restrictions(&self) -> (usize, &[super::lock::Entry]) {
        (0, &[])
    }
    fn policy(&self, hands: usize, out: &mut [f64]);
    fn update(self, own: &[f64], policy: &[f64], actions: &[f64], node: &[f64]);
}

impl Play for &[f64] {
    const LEARN: bool = false;
    fn split(self, n: usize) -> (Self, Self) {
        self.split_at(n)
    }
    fn policy(&self, _: usize, out: &mut [f64]) {
        out.copy_from_slice(self)
    }
    fn update(self, _: &[f64], _: &[f64], _: &[f64], _: &[f64]) {}
}

pub(super) struct Sweep<'a, T> {
    pub(super) workers: usize,
    pub(super) game: &'a Game<T>,
    pub(super) cancel: &'a AtomicBool,
    hands: [usize; 3],
    base: [usize; 3],
    total: usize,
}

pub(super) struct Work {
    weights: [Vec<f64>; 3],
    result: Vec<f64>,
    scratch: Vec<f64>,
    scans: Vec<Scan>,
}

// A branch borrows a contiguous region for its strategy traversal and
// zero (dense) or one rank scratch per active worker.
struct Scratch<'a> {
    values: &'a mut [f64],
    scans: &'a mut [Scan],
}

impl<'a, T: Storage> Sweep<'a, T> {
    pub(super) fn new(game: &'a Game<T>, cancel: &'a AtomicBool) -> Self {
        let hands = game.cards().hands.each_ref().map(Vec::len);
        Self {
            game,
            cancel,
            hands,
            workers: 1,
            base: [0, hands[0], hands[0] + hands[1]],
            total: hands.iter().sum(),
        }
    }

    fn footprint(&self) -> Footprint<'a> {
        Footprint {
            map: &self.game.map,
            by_hand: self.game.table.work(self.game.stats()).by_hand,
            total: self.total,
            hands: self.hands,
            workers: self.workers,
        }
    }

    pub(super) fn workspace_bytes(&self) -> usize {
        self.footprint().workspace_bytes()
            + self
                .game
                .table
                .work(self.game.stats())
                .bytes(self.footprint().groups())
    }

    pub(super) fn workspace(&self) -> Work {
        Work {
            weights: self
                .game
                .cards()
                .hands
                .each_ref()
                .map(|v| v.iter().map(|h| f64::from(h.weight)).collect()),
            result: vec![0.; 2 * self.total],
            scratch: vec![0.; self.footprint().space(0)],
            scans: self
                .game
                .table
                .work(self.game.stats())
                .buffers(self.footprint().groups()),
        }
    }

    pub(super) fn run<P: Play>(&self, rows: P, work: &mut Work) -> Result<(), String> {
        let constraints = self.game.locks();
        if constraints.is_empty() {
            self.plain(rows, work)
        } else {
            self.plain(
                restricted::Restricted {
                    play: rows,
                    offset: 0,
                    rows: &constraints.rows,
                },
                work,
            )
        }
    }

    fn plain<P: Play>(&self, rows: P, work: &mut Work) -> Result<(), String> {
        let cards = self.game.cards();
        let root = cards.board(cards.start().len(), 0).unwrap();
        let len = if P::LEARN { self.total } else { self.total * 2 };
        self.visit(
            0,
            root,
            work.weights.each_ref().map(Vec::as_slice),
            rows,
            &mut work.result[..len],
            Scratch {
                values: &mut work.scratch,
                scans: &mut work.scans,
            },
        )
    }

    pub(super) fn values(&self, work: &Work) -> [Values; 3] {
        [0, 1, 2].map(|s| {
            let dot = |offset: usize| {
                work.weights[s]
                    .iter()
                    .zip(&work.result[offset + self.base[s]..])
                    .map(|(&p, &v)| p * v)
                    .sum::<f64>()
                    / self.game.mass()
            };
            Values {
                policy: dot(0),
                best_response: dot(self.total),
            }
        })
    }

    /// Run the profile from an already dealt board. The caller split
    /// across its cards, so play this copy once and visit later chance
    /// nodes in the ordinary way. Return unnormalized net ticks.
    pub(super) fn on_board(
        &self,
        node: usize,
        board: Board,
        reach: &[Vec<f64>; 3],
        rows: &[f64],
        work: &mut Work,
    ) -> Result<[f64; 3], String> {
        debug_assert_eq!(self.workers, 1);
        self.play(
            node,
            board,
            reach.each_ref().map(Vec::as_slice),
            rows,
            &mut work.result,
            Scratch {
                values: &mut work.scratch,
                scans: &mut work.scans,
            },
        )?;
        Ok([0, 1, 2].map(|s| {
            reach[s]
                .iter()
                .zip(&work.result[self.base[s]..])
                .map(|(w, v)| w * v)
                .sum()
        }))
    }

    fn visit<P: Play>(
        &self,
        i: usize,
        prefix: Board,
        reach: [&[f64]; 3],
        mut rows: P,
        out: &mut [f64],
        tmp: Scratch<'_>,
    ) -> Result<(), String> {
        let b = self.game.map.blocks[i];
        if b.copies == 1 {
            return self.play(i, prefix, reach, rows, out, tmp);
        }
        let cards = self.game.cards();
        out.fill(0.);
        if self.workers > 1 {
            self.chance(i, prefix.index() * b.copies, reach, rows, out, tmp)?;
        } else {
            let (child, floats) = tmp.values.split_at_mut(out.len());
            for j in 0..b.copies {
                let board = cards.board(b.len, prefix.index() * b.copies + j).unwrap();
                let (sub, rest) = rows.split(b.span);
                rows = rest;
                self.play(
                    i,
                    board,
                    reach,
                    sub,
                    child,
                    Scratch {
                        values: floats,
                        scans: tmp.scans,
                    },
                )?;
                add(out, child);
            }
        }
        // Invalid board/deal pairs contributed zero at the leaves. Each
        // legal triple has the same number of available continuations.
        let legal = cards.paths_per_deal(b.len) / cards.paths_per_deal(prefix.cards().len());
        for v in out {
            *v /= legal as f64;
        }
        Ok(())
    }

    fn play<P: Play>(
        &self,
        i: usize,
        board: Board,
        reach: [&[f64]; 3],
        rows: P,
        out: &mut [f64],
        tmp: Scratch<'_>,
    ) -> Result<(), String> {
        let blocks = &self.game.map.blocks;
        let b = blocks[i];
        let Some(actor) = b.actor else {
            let (v, best) = out.split_at_mut(self.total);
            if self.workers > 1 && tmp.scans.len() > 1 && forced::contested(&self.game.map, i) {
                self.forced(b.first, board, reach, v, tmp)?;
            } else {
                let (one, rest) = v.split_at_mut(self.hands[0]);
                let (two, three) = rest.split_at_mut(self.hands[1]);
                self.game.table.leaf(
                    b.first,
                    board,
                    reach,
                    [one, two, three],
                    tmp.scans.first_mut(),
                    self.cancel,
                )?;
            }
            if !P::LEARN {
                best.copy_from_slice(v);
            }
            return Ok(());
        };
        if b.width == 1 {
            return self.visit(b.first, board, reach, rows, out, tmp);
        }

        let n = self.hands[actor];
        let base = self.base[actor];
        let (here, mut rest) = rows.split(b.local);
        let Scratch { values: tmp, scans } = tmp;
        let (prob, tmp) = tmp.split_at_mut(b.local);
        let (actions, tmp) = tmp.split_at_mut(if P::LEARN { b.local } else { 0 });
        here.policy(n, prob);
        let parallel = self.workers > 1 && river::single_board(&self.game.map);
        let (next, tmp) = tmp.split_at_mut(if parallel { 0 } else { n });
        let slots = if parallel { b.width } else { 1 };
        let (children, tmp) = tmp.split_at_mut(slots * out.len());
        if parallel {
            // Run complete subtrees first, then mix below in action order.
            let (sub, tail) = rest.split(b.span - b.local);
            rest = tail;
            river::Branches {
                sweep: self,
                board,
                reach,
                actor,
                first: b.first,
                policy: prob,
                stride: out.len(),
            }
            .run(sub, children, Scratch { values: tmp, scans })?;
        }
        out.fill(0.);
        if !P::LEARN {
            out[self.total + base..self.total + base + n].fill(f64::NEG_INFINITY);
        }
        let (offset, locked) = here.restrictions();
        for (a, policy) in prob.chunks_exact_mut(n).enumerate() {
            let slot = if parallel { a * out.len() } else { 0 };
            let child = &mut children[slot..slot + out.len()];
            if !parallel {
                for j in 0..n {
                    next[j] = reach[actor][j] * policy[j];
                }
                let mut branch = reach;
                branch[actor] = next;
                let id = b.first + a;
                let successor = blocks[id];
                let (sub, tail) = rest.split(successor.span * successor.copies);
                rest = tail;
                self.visit(
                    id,
                    board,
                    branch,
                    sub,
                    child,
                    Scratch { values: tmp, scans },
                )?;
            }
            // Opponents already see this action in their counterfactual
            // mass. Only the acting player mixes or chooses here.
            add(&mut out[..base], &child[..base]);
            add(&mut out[base + n..self.total], &child[base + n..self.total]);
            for j in 0..n {
                out[base + j] += policy[j] * child[base + j];
            }
            if P::LEARN {
                actions[a * n..(a + 1) * n].copy_from_slice(&child[base..base + n]);
            } else {
                let begin = self.total + base;
                add(&mut out[self.total..begin], &child[self.total..begin]);
                add(&mut out[begin + n..], &child[begin + n..]);
                for j in begin..begin + n {
                    out[j] = out[j].max(child[j]);
                }
                // No later branch reads this action's probabilities. Reuse
                // the slots to retain the continuation values of locked hands.
                for entry in locked {
                    let h = entry.hand(offset);
                    policy[h] = child[begin + h];
                }
            }
        }
        for entry in locked {
            let h = entry.hand(offset);
            if P::LEARN {
                entry.choices(offset, actions, out[base + h])?;
            } else {
                out[self.total + base + h] = entry.best(offset, prob)?;
            }
        }
        here.update(reach[actor], prob, actions, &out[base..base + n]);
        Ok(())
    }
}

fn add(sum: &mut [f64], data: &[f64]) {
    for (x, v) in sum.iter_mut().zip(data) {
        *x += v;
    }
}

pub(super) struct Footprint<'a> {
    map: &'a Map,
    by_hand: bool,
    hands: [usize; 3],
    total: usize,
    pub(super) workers: usize,
}

impl<'a> Footprint<'a> {
    pub(super) fn new(
        cards: &Cards,
        map: &'a Map,
        workers: usize,
        load: super::terminal::Load,
    ) -> Result<Self, String> {
        let hands = cards.hands.each_ref().map(Vec::len);
        Ok(Self {
            map,
            by_hand: load.by_hand,
            hands,
            total: hands.iter().sum(),
            workers: parallel::effective(map, workers, load)?,
        })
    }

    pub(super) fn bytes(&self) -> usize {
        self.workspace_bytes()
            + if self.workers > 1 {
                self.workers * parallel::STACK
            } else {
                0
            }
    }

    pub(super) fn workspace_bytes(&self) -> usize {
        size_of::<Work>() + (3 * self.total + self.space(0)) * size_of::<f64>()
    }

    // Give the pool enough independent action groups to steal unfinished
    // betting lines. Four per worker reduced wall time on the three broad
    // river menus. Bound the extra scratch by both leaf count and hand work.
    pub(super) fn groups(&self) -> usize {
        if self.workers <= 1 || !river::single_board(self.map) {
            return self.workers;
        }
        let leaves = self.map.stats.terminals;
        (self.workers * 4)
            .min(32)
            .min(leaves / 2)
            .min(leaves * self.total / 4000)
            .max(self.workers)
    }

    // The river split reserves one bounded region per group. Each must
    // fit a serial path, plus its share of simultaneous sibling outputs.
    fn river_lane(&self, i: usize) -> usize {
        let b = self.map.blocks[i];
        let here = if b.width > 1 {
            // Up to two policy-sized arrays. A serial worker holds one
            // result. A fork shares all results between at least two workers.
            let serial = 2 * b.local + 2 * self.total;
            let fork = b.local + b.width * self.total;
            self.hands[b.actor.unwrap()] + serial.max(fork)
        } else {
            0
        };
        here + (0..b.width)
            .map(|a| self.river_lane(b.first + a))
            .max()
            .unwrap_or(0)
    }

    fn space(&self, i: usize) -> usize {
        let b = self.map.blocks[i];
        if self.workers > 1 && i == 0 && river::single_board(self.map) {
            return self.groups() * self.river_lane(i);
        }
        if b.copies > 1 && self.workers > 1 {
            let serial = Self {
                workers: 1,
                ..*self
            };
            return b.copies * 2 * self.total + self.workers * (serial.space(i) - 2 * self.total);
        }
        if self.workers > 1 && self.by_hand && forced::contested(self.map, i) {
            return forced::BATCH * self.total;
        }
        let chance = if b.copies > 1 { 2 * self.total } else { 0 };
        let local = if b.width > 1 {
            2 * b.local + self.hands[b.actor.unwrap()] + 2 * self.total
        } else {
            0
        };
        chance
            + local
            + (0..b.width)
                .map(|a| self.space(b.first + a))
                .max()
                .unwrap_or(0)
    }
}
