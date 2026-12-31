//! One external-sampling pass. Opponent actions are already sampled
//! from their policies, so their reach must not multiply the regret again.

use super::{History, Position};
use crate::{
    play::Random,
    table::{Action, MAX_SEATS, MAX_SIZES, deals::sample::Sample, heads_up::class_index},
};

pub(super) const ACTIONS: usize = MAX_SIZES + 3; // Fold, call, totals and all-in.
const ROOT: u32 = u32::MAX;

/// Regret changes from one visit, in public action order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visit {
    pub history: History,
    /// The traversing seat's starting hand in the 13 by 13 grid.
    pub class: u8,
    parent: u32,
    action: u8,
    pub(super) known: u32,
    len: u8,
    change: [f64; ACTIONS],
}

impl Visit {
    /// Index of the previous choice by this seat in this pass, and the
    /// action it took to get here. Parents always precede their children.
    pub fn previous(&self) -> Option<(usize, usize)> {
        (self.parent != ROOT).then_some((self.parent as usize, self.action as usize))
    }

    /// Net ticks relative to the value of the played mixture.
    pub fn changes(&self) -> &[f64] {
        &self.change[..self.len as usize]
    }
}

/// Reusable, bounded scratch space. Stores no opponent hands or ranks.
pub struct Trace {
    pub(super) visits: Vec<Visit>,
    capacity: usize,
}

impl Trace {
    pub fn new(capacity: usize) -> Result<Self, &'static str> {
        if !(1..=262_144).contains(&capacity) {
            return Err("Choose room for 1 to 262144 decisions per sampling buffer.");
        }
        let mut visits = Vec::new();
        visits
            .try_reserve_exact(capacity)
            .map_err(|_| "Cannot allocate the sampling buffer.")?;
        Ok(Self { visits, capacity })
    }

    pub fn visits(&self) -> &[Visit] {
        &self.visits
    }

    /// Estimate one player's value on a fixed deal. The policy must be
    /// a fixed function of the public position and the acting player's
    /// own starting class. Fill in nonnegative action weights, initially
    /// all equal. Supply independent seeds for independent passes.
    pub fn sample(
        &mut self,
        start: Position<'_>,
        deal: &Sample,
        player: usize,
        seed: u64,
        policy: impl Fn(Position<'_>, usize, &mut [f64]),
    ) -> Result<f64, &'static str> {
        self.visits.clear();
        if deal.combos().len() != start.game.stacks.len() || player >= deal.combos().len() {
            return Err("Match the cards and the player to the table.");
        }
        let result = self.append(
            start,
            &Hands::new(deal),
            player,
            seed,
            &|p, h, w| {
                policy(p, h, w);
                0
            },
            &[],
        );
        if result.is_err() {
            self.visits.clear();
        }
        result
    }

    pub(super) fn scale(&mut self, first: usize, weight: f64) {
        for visit in &mut self.visits[first..] {
            for d in &mut visit.change[..visit.len as usize] {
                *d *= weight;
            }
        }
    }

    pub(super) fn append(
        &mut self,
        start: Position<'_>,
        deal: &Hands<'_>,
        player: usize,
        seed: u64,
        policy: &impl Fn(Position<'_>, usize, &mut [f64]) -> u32,
        tree: &[Branch<'_>],
    ) -> Result<f64, &'static str> {
        Walk {
            player,
            ranks: deal.ranks,
            classes: deal.classes,
            policy,
            random: Random(seed),
            trace: self,
        }
        .value(
            tree.first().copied().unwrap_or_else(|| Branch::new(start)),
            tree,
            ROOT,
            0,
        )
    }
}

// The deal is shared across all traversals. The policy still sees only
// the acting seat's own class at each decision.
pub(super) struct Hands<'a> {
    classes: [u8; MAX_SEATS],
    ranks: &'a [u8],
}

impl<'a> Hands<'a> {
    pub(super) fn new(deal: &'a Sample) -> Self {
        let mut classes = [0; MAX_SEATS];
        for (h, &id) in classes.iter_mut().zip(deal.combos()) {
            *h = class_index(id as usize).unwrap() as u8;
        }
        Self {
            classes,
            ranks: deal.ranks(),
        }
    }
}

// Reuse just the shallow public positions. No hands, payoffs or mutable
// strategies live here. Deeper positions still expand on demand.
#[derive(Clone, Copy)]
pub(super) struct Branch<'a> {
    pos: Position<'a>,
    first: usize,
    count: usize,
}

impl<'a> Branch<'a> {
    fn new(pos: Position<'a>) -> Self {
        Self {
            pos,
            first: 0,
            count: 0,
        }
    }
    pub(super) fn prefix(root: Position<'a>, limit: usize) -> Result<Vec<Self>, &'static str> {
        let mut tree = Vec::new();
        if limit == 0 {
            return Ok(tree);
        }
        tree.try_reserve_exact(limit)
            .map_err(|_| "Cannot reserve the preflop prefix.")?;
        tree.push(Self::new(root));
        let mut i = 0;
        while i < tree.len() && tree.len() + ACTIONS <= limit {
            let first = tree.len();
            for (_, child) in tree[i].pos.choices() {
                tree.push(Self::new(child));
            }
            tree[i].first = first;
            tree[i].count = tree.len() - first;
            i += 1;
        }
        Ok(tree)
    }
}

struct Walk<'a, F> {
    player: usize,
    ranks: &'a [u8],
    classes: [u8; MAX_SEATS],
    policy: &'a F,
    random: Random,
    trace: &'a mut Trace,
}

impl<F: Fn(Position<'_>, usize, &mut [f64]) -> u32> Walk<'_, F> {
    fn value<'p>(
        &mut self,
        b: Branch<'p>,
        tree: &[Branch<'p>],
        parent: u32,
        action: u8,
    ) -> Result<f64, &'static str> {
        let pos = b.pos;
        if pos.live_mask() & (1 << self.player) == 0 {
            return Ok(-f64::from(pos.bets()[self.player] + pos.game.ante));
        }
        let Some(actor) = pos.actor() else {
            return Ok(pos.net(self.player, self.ranks)? as f64);
        };
        if b.first != 0 {
            return self.move_at(b, tree, (parent, action), actor, b.count, |i| {
                tree[b.first + i]
            });
        }
        let game = pos.game;
        let mut actions = [Action::Fold; ACTIONS];
        let mut len = 0;
        {
            for action in pos
                .state
                .actions(game, actor, &game.raises, |s| game.stacks[s] - game.ante)
            {
                actions[len] = action;
                len += 1;
            }
        }
        // A sampled opponent needs a menu and just one successor.
        let next = |i: usize| {
            let cap = game.stacks[actor] - game.ante;
            let state = pos.state.play(game.stacks.len(), actor, cap, actions[i]);
            Branch::new(Position {
                game,
                state,
                history: pos.history.child(i),
            })
        };
        self.move_at(b, tree, (parent, action), actor, len, next)
    }

    #[inline]
    fn move_at<'p>(
        &mut self,
        b: Branch<'p>,
        tree: &[Branch<'p>],
        (parent, action): (u32, u8),
        actor: usize,
        len: usize,
        next: impl Fn(usize) -> Branch<'p>,
    ) -> Result<f64, &'static str> {
        let pos = b.pos;
        let class = self.classes[actor];
        let mut weights = [1.; ACTIONS];
        let weights = &mut weights[..len];
        let known = (self.policy)(pos, class as usize, weights);
        if weights.iter().any(|v| *v < 0. || !v.is_finite()) {
            return Err("Action weights must be finite and nonnegative.");
        }
        if actor != self.player {
            let a = self.random.pick(weights.iter().copied())?;
            return self.value(next(a), tree, parent, action);
        }
        let total = weights.iter().sum::<f64>();
        if !total.is_normal() {
            return Err("Use a positive, representable total action weight.");
        }
        let index = self.trace.visits.len();
        if index == self.trace.capacity {
            return Err(
                "The sampling buffer is full. Reduce the betting options or increase memory.",
            );
        }
        let mut change = [0.; ACTIONS];
        self.trace.visits.push(Visit {
            known,
            history: pos.history(),
            class,
            parent,
            action,
            len: len as u8,
            change,
        });
        let mut value = 0.;
        for i in 0..len {
            change[i] = self.value(next(i), tree, index as u32, i as u8)?;
            value += (weights[i] / total) * change[i];
        }
        for x in &mut change[..len] {
            *x -= value;
        }
        self.trace.visits[index].change = change;
        Ok(value)
    }
}
