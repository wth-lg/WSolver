use super::{Analysis, Card, Profile, check};
use crate::three::physical::Storage;
use std::sync::atomic::AtomicBool;

#[derive(Debug)]
pub enum Reading {
    Act(Analysis),
    Deal(Deck),
    End(Outcome),
}

#[derive(Debug)]
pub struct Deck {
    /// Probability of the betting line given the visible cards. None if
    /// the ranges never allow them, zero if the players never get here.
    pub reach: Option<f64>,
    /// Structurally possible cards in deck order, including those made
    /// unreachable by betting. Never reveals which hands were dealt.
    pub next: Vec<Next>,
}

#[derive(Debug)]
pub struct Next {
    pub card: Card,
    /// Conditional on reaching this line. None if the line is unplayed.
    pub probability: Option<f64>,
}

#[derive(Debug)]
pub struct Outcome {
    pub reach: Option<f64>,
    /// Conditional net ticks relative to the entered stacks, including
    /// any forced runout. None if nobody reaches this outcome.
    pub net: Option<[f64; 3]>,
}

impl<T: Storage> Profile<T> {
    /// Solver storage for the game, profile and one reading at a time.
    pub fn read_bytes(&self) -> usize {
        let n = self
            .game
            .cards()
            .hands()
            .iter()
            .map(Vec::len)
            .sum::<usize>();
        let load = self.game.table.work(self.game.stats());
        let lane = size_of::<[Vec<f64>; 3]>() + n * size_of::<f64>();
        self.analysis_bytes().max(
            self.game.profile_bytes()
                + load.bytes(1)
                + (1 + usize::from(load.by_hand)) * lane
                + size_of::<Reading>()
                + 52 * size_of::<Next>()
                + size_of::<[f64; 52]>(),
        )
    }

    /// Visit a node with the cards revealed so far. Between streets, pass
    /// the child node and append one card at a time. The board must contain
    /// the start and every card needed by earlier decisions.
    pub fn read(
        &self,
        node: usize,
        board: &[Card],
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Reading, String> {
        self.read_with_workers(node, board, 1, memory_mib, cancel)
    }

    /// As [Self::read], allowing parallel action analysis. The original
    /// memory limit applies to all workers together.
    pub fn read_with_workers(
        &self,
        node: usize,
        board: &[Card],
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Reading, String> {
        check(cancel)?;
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 card workers".into());
        }
        let game = &self.game;
        let b = game.map.blocks.get(node).ok_or("unknown betting node")?;
        let first = if node == 0 {
            game.cards().start().len()
        } else {
            game.map.blocks[b.parent].len
        };
        let Some(visible) = game
            .cards()
            .lookup(board)
            .filter(|_| (first..=b.len).contains(&board.len()))
        else {
            return Err(
                "supply the starting cards and those revealed before this decision, in order"
                    .into(),
            );
        };
        if !(1..=crate::MAX_SOLVE_MIB).contains(&memory_mib) || self.read_bytes() > memory_mib << 20
        {
            return Err(format!(
                "reading this hand needs {} MiB. Use 1–8192 MiB or a smaller tree.",
                self.read_bytes().div_ceil(1 << 20)
            ));
        }
        let pending = board.len() < b.len;
        if !pending && b.actor.is_some() {
            return self
                .analyze_with_workers(node, board, workers, memory_mib, cancel)
                .map(Reading::Act);
        }

        let reach = self.reaches(node, board);
        let totals =
            game.table
                .totals((!pending).then_some(b.first), visible, &reach, None, cancel)?;
        let Totals {
            prior,
            mass,
            possible,
            weights,
            net,
        } = totals;
        let reach = (prior > 0.).then(|| (mass / prior).min(1.));
        if pending {
            let denom = mass * (52 - board.len() - 6) as f64;
            let mut next = Vec::with_capacity(possible.count_ones() as usize);
            for (i, w) in weights.into_iter().enumerate() {
                if possible & (1 << i) != 0 {
                    next.push(Next {
                        card: i as Card,
                        probability: (mass > 0.).then(|| w / denom),
                    });
                }
            }
            Ok(Reading::Deal(Deck { reach, next }))
        } else {
            Ok(Reading::End(Outcome {
                reach,
                net: (mass > 0.).then(|| net.map(|v| v / mass)),
            }))
        }
    }
}

pub struct Totals {
    pub(super) prior: f64,
    pub(super) mass: f64,
    pub(super) possible: u64,
    pub(super) weights: [f64; 52],
    pub(super) net: [f64; 3],
}
pub trait Observe {
    fn totals(
        &self,
        terminal: Option<usize>,
        visible: super::Board,
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Totals, String>;
}

impl Observe for super::game::Dense {
    fn totals(
        &self,
        terminal: Option<usize>,
        visible: super::Board,
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Totals, String> {
        let board = visible.cards();
        let ranges = self.ranks.cards().hands();
        let public = board.iter().fold(0u64, |mask, &v| mask | (1 << v));
        let mut prior = 0.;
        let mut mass = 0.;
        let mut possible = 0u64;
        let mut weights = [0.; 52];
        let mut net = [0.; 3];
        for (i, t) in self.ranks.deals().iter().enumerate() {
            if i % 4096 == 0 {
                check(cancel)?;
            }
            let blocked = self.masks[i];
            if blocked & public != 0 {
                continue;
            }
            let ids = t.map(usize::from);
            if initial.is_some_and(|r| (0..3).any(|p| r[p][ids[p]] == 0.)) {
                continue;
            }
            let w = reach[0][ids[0]] * reach[1][ids[1]] * reach[2][ids[2]];
            prior += (0..3)
                .map(|p| {
                    initial.map_or_else(|| f64::from(ranges[p][ids[p]].weight), |r| r[p][ids[p]])
                })
                .product::<f64>();
            mass += w;
            if let Some(id) = terminal {
                if w > 0. {
                    let payout = self.payout(id, visible, i).unwrap();
                    for p in 0..3 {
                        net[p] += w * payout[p];
                    }
                }
            } else {
                let mut free = ((1u64 << 52) - 1) & !(blocked | public);
                possible |= free;
                // Sum positive weights directly. Subtracting blockers from
                // the total could erase rare cards in skewed distributions.
                if w > 0. {
                    while free != 0 {
                        weights[free.trailing_zeros() as usize] += w;
                        free &= free - 1;
                    }
                }
            }
        }
        check(cancel)?;
        Ok(Totals {
            prior,
            mass,
            possible,
            weights,
            net,
        })
    }
}
