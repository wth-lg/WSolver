use super::*;
use super::{distribution::Branch, game::Next};
use crate::table::turn::{
    Engine, Evaluation, RIVERS, Values,
    sweep::{Work, reduce},
};
use std::ops::Range;

/// Only values on edges leaving the flop are visible to the earlier
/// game. A best reply can adapt to a turn only after the flop closes.
pub(super) struct Walk<'a> {
    game: &'a Game,
    pool: &'a ThreadPool,
    stop: &'a AtomicBool,
    next: Engine,
    pub opening: Work,
    exits: Vec<usize>,
}

impl<'a> Walk<'a> {
    pub fn new(game: &'a Game, pool: &'a ThreadPool, stop: &'a AtomicBool) -> Self {
        let n = game.layout.nodes;
        let mut widths = [0; 2];
        for b in &game.turns.branches {
            for (w, row) in widths.iter_mut().zip(&b.links) {
                *w = (*w).max(row.len());
            }
        }
        let next = Engine {
            plan: game.turns.branches[0].data.plan.clone(),
            turn: Work::new(n, widths, false),
            rivers: (0..RIVERS).map(|_| Work::new(n, widths, true)).collect(),
        };
        let exits = game
            .rows
            .iter()
            .flatten()
            .flat_map(|r| r.children.clone())
            .filter(|&i| game.rows[i].is_none())
            .collect();
        Self {
            game,
            pool,
            stop,
            next,
            opening: Work::new(n, game.layout.hands, false),
            exits,
        }
    }

    pub fn pass(
        &mut self,
        s: usize,
        policy: &mut [f64],
        best: bool,
        mut after: impl FnMut(&Engine, Range<usize>, &mut [f64]),
    ) -> bool {
        let open = self.game.layout.opening;
        let (root, rest) = policy.split_at_mut(open);
        let (pool, stop) = (self.pool, self.stop);
        self.walk(s, root, best, |e, b| {
            let part = b.data.span.clone();
            let below = &mut rest[part.start - open..part.end - open];
            if !e.pass(s, below, pool, stop, best) {
                return false;
            }
            after(e, part, below);
            true
        })
    }

    pub(super) fn walk(
        &mut self,
        s: usize,
        policy: &[f64],
        best: bool,
        mut visit: impl FnMut(&mut Engine, &Branch<Next>) -> bool,
    ) -> bool {
        let g = self.game;
        let width = g.layout.hands[s];
        let lead = &mut self.opening;
        lead.values.fill(0.);
        if best {
            lead.best.fill(0.)
        }
        for branch in &g.turns.branches {
            if self.stop.load(Ordering::Relaxed) {
                return false;
            }
            let links = &branch.links[s];
            let n = links.len();
            let e = &mut self.next;
            e.plan = branch.data.plan.clone();
            let size = branch.links.each_ref().map(Vec::len);
            e.turn.reshape(g.layout.nodes, size);
            for work in &mut e.rivers {
                work.reshape(g.layout.nodes, size);
            }
            if !visit(e, branch) {
                return false;
            }
            let add = |i: usize, parent: &mut [f64], child: &[f64]| {
                let dst = &mut parent[i * width..(i + 1) * width];
                for (link, &v) in links.iter().zip(&child[i * n..]) {
                    dst[link.parent] += link.given_hand * v;
                }
            };
            for &i in &self.exits {
                add(i, &mut lead.values, &e.turn.values);
                if best {
                    add(i, &mut lead.best, &e.turn.best);
                }
            }
            // Own action reach before a public turn is identical in every
            // branch where that pair is possible. Never weight it twice.
            for (i, r) in g.rows.iter().enumerate() {
                if r.as_ref().is_some_and(|r| r.side == s) {
                    for (link, &v) in links.iter().zip(&e.turn.reach[s][i * n..]) {
                        lead.reach[s][i * width + link.parent] = v;
                    }
                }
            }
        }
        for (i, r) in g.rows.iter().enumerate().rev() {
            let Some(r) = r else { continue };
            let mix = (s == r.side).then(|| &policy[r.cells.clone()]);
            reduce(i, width, r, &mut lead.values, mix, false);
            if best {
                reduce(i, width, r, &mut lead.best, mix, true)
            }
        }
        !self.stop.load(Ordering::Relaxed)
    }

    pub fn measure(&mut self, policy: &mut [f64]) -> Option<Evaluation> {
        self.measure_with(|w, s| w.pass(s, policy, true, |_, _, _| {}))
    }

    pub(super) fn measure_with(
        &mut self,
        mut play: impl FnMut(&mut Self, usize) -> bool,
    ) -> Option<Evaluation> {
        let mut read = |s: usize| {
            if !play(self, s) {
                return None;
            }
            let hands = &self.game.turns.hands[s];
            let mean = |data: &[f64]| {
                hands
                    .iter()
                    .zip(data)
                    .map(|(h, x)| h.probability * x)
                    .sum::<f64>()
            };
            let by_hand = self.opening.values[..hands.len()].to_vec();
            let reply = self.opening.best[..hands.len()].to_vec();
            Some(Values {
                played: mean(&by_hand),
                best: mean(&reply),
                by_hand,
                reply,
            })
        };
        Some(Evaluation {
            seats: [read(0)?, read(1)?],
        })
    }
}

impl Game {
    /// Both best replies against the same profile. Values are in ticks
    /// from the flop. Refresh scratch copies of the flop rows in place.
    pub fn evaluate(
        &self,
        profile: &mut [f64],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Evaluation>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        self.synchronize(profile)?;
        Ok(Walk::new(self, pool, stop).measure(profile))
    }
}
