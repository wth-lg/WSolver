use super::{Card, Columns, Game, check};
use crate::table::streets::Node;
use crate::three::physical::Storage;
use std::sync::atomic::AtomicBool;

/// One player's observation. The public node determines the full betting
/// history and its choices. No deal index or opposing cards are exposed.
pub struct Info<'a> {
    pub node: Node<'a>,
    pub board: &'a [Card],
    pub hand: [Card; 2],
}

pub struct Profile<T = super::Dense> {
    pub(super) game: Game<T>,
    pub(super) policy: Vec<f64>,
}

/// A decision conditioned on a specific ordered board. Rates follow
/// [Node::choices] order. Shares and policies are fractions in 0–1.
#[derive(Debug)]
pub struct Decision {
    pub seat: usize,
    /// Probability of these cards if all hands are dealt out.
    pub board_chance: f64,
    /// Probability of the betting line conditional on the board being
    /// possible. None when no private deal permits these cards.
    pub reach: Option<f64>,
    /// Range strategy. None when no deal takes this line.
    pub rates: Option<Vec<f64>>,
    /// All hands that can be dealt on this board, even off the played line.
    pub hands: Vec<Hand>,
}

#[derive(Debug)]
pub struct Hand {
    pub index: usize,
    pub cards: [Card; 2],
    /// This hand's fraction of the range on this line. None if nobody arrives.
    pub share: Option<f64>,
    /// Unnormalized opposing reach for conditional action prices.
    pub opposing_mass: f64,
    /// Effective fixed actions at this board, including any determined remainder.
    pub lock: Option<super::lock::Mix>,
    pub policy: Vec<f64>,
}

impl<T: Storage> Game<T> {
    /// Game and one f64 strategy per choice, excluding runtime overhead,
    /// callback-owned storage and any subsequent queries.
    pub fn profile_bytes(&self) -> usize {
        self.retained_bytes + size_of::<Vec<f64>>() + self.stats().cells * size_of::<f64>()
    }

    /// Supply probabilities in action order. Forced moves are automatic.
    /// After validation, locks take their fixed shares. The supplied open
    /// probabilities share the rest, uniformly if their sum is zero.
    /// The callback sees each hand that does not overlap the public cards,
    /// whether or not the opponents' ranges can reach that decision.
    pub fn profile(
        self,
        memory_mib: usize,
        cancel: &AtomicBool,
        mut fill: impl FnMut(Info<'_>, &mut [f64]),
    ) -> Result<Profile<T>, String> {
        check(cancel)?;
        if !(1..=crate::MAX_SOLVE_MIB).contains(&memory_mib)
            || self.profile_bytes() > memory_mib << 20
        {
            return Err(format!(
                "game and strategy need {} MiB. Use 1–8192 MiB or a smaller tree.",
                self.profile_bytes().div_ceil(1 << 20)
            ));
        }
        let mut policy = vec![0.; self.stats().cells];
        for (id, b) in self.map.blocks.iter().enumerate() {
            if b.width < 2 {
                continue;
            }
            let node = self.tree().node(id).unwrap();
            for i in 0..self.cards().boards(b.len) {
                check(cancel)?;
                let board = self.cards().board(b.len, i).unwrap();
                let cols = self.columns(id, board.cards()).unwrap();
                for (h, c) in self.cards().hands[cols.seat].iter().enumerate() {
                    let mut buf = [0.; 7];
                    let row = &mut buf[..cols.actions];
                    if c.cards.iter().any(|v| board.cards().contains(v)) {
                        row.fill(1. / cols.actions as f64);
                    } else {
                        fill(
                            Info {
                                node,
                                board: board.cards(),
                                hand: c.cards,
                            },
                            row,
                        );
                        let sum = row.iter().sum::<f64>();
                        if row.iter().any(|p| !(0.0..=1.0).contains(p)) || (sum - 1.).abs() > 1e-10
                        {
                            return Err(format!(
                                "expected a probability distribution at node {id}, board {i}, hand {h}"
                            ));
                        }
                        for p in &mut *row {
                            *p /= sum;
                        }
                    }
                    for (a, &p) in row.iter().enumerate() {
                        policy[cols.cell(h, a).unwrap()] = p;
                    }
                }
            }
        }
        check(cancel)?;
        self.locks().distribute(&mut policy);
        Ok(Profile { game: self, policy })
    }
}

impl<T: Storage> Profile<T> {
    pub fn game(&self) -> &Game<T> {
        &self.game
    }
    pub fn policy(&self) -> &[f64] {
        &self.policy
    }

    pub(super) fn probability(&self, columns: Columns, hand: usize, action: usize) -> f64 {
        columns.cell(hand, action).map_or(1., |i| self.policy[i])
    }

    pub(super) fn reaches(&self, node: usize, board: &[Card]) -> [Vec<f64>; 3] {
        let mut reach = self
            .game
            .cards()
            .hands
            .each_ref()
            .map(|v| v.iter().map(|h| f64::from(h.weight)).collect::<Vec<_>>());
        self.actions_since(0, node, board, &mut reach);
        reach
    }

    /// Multiply the strategy factors along a known branch starting at
    /// an ancestor. Only the acting seat's own reach changes at each step.
    pub(super) fn actions_since(
        &self,
        ancestor: usize,
        mut node: usize,
        board: &[Card],
        reach: &mut [Vec<f64>; 3],
    ) {
        let blocks = &self.game.map.blocks;
        while node != ancestor {
            let parent = blocks[node].parent;
            let b = blocks[parent];
            let action = node - b.first;
            let cols = self.game.columns(parent, &board[..b.len]).unwrap();
            for (i, v) in reach[cols.seat].iter_mut().enumerate() {
                *v *= self.probability(cols, i, action);
            }
            node = parent;
        }
    }

    pub fn inspect(
        &self,
        node: usize,
        board: &[Card],
        cancel: &AtomicBool,
    ) -> Result<Decision, String> {
        check(cancel)?;
        let g = &self.game;
        let cols = g
            .columns(node, board)
            .ok_or("choose a decision and its exact public cards")?;
        let seat = cols.seat;
        let reach = self.reaches(node, board);
        let ranges = &g.cards().hands;
        let Support {
            possible,
            opposing,
            board_mass,
        } = g.table.support(seat, board, &reach, None, cancel)?;
        let mass = opposing
            .iter()
            .zip(&reach[seat])
            .map(|(&v, &w)| v * w)
            .sum::<f64>();
        let mut rates = vec![0.; cols.actions];
        let mut hands = Vec::with_capacity(cols.hands);
        for (index, c) in ranges[seat].iter().enumerate() {
            if !possible[index] {
                continue;
            }
            let share = (mass > 0.).then(|| opposing[index] * reach[seat][index] / mass);
            let policy = (0..cols.actions)
                .map(|a| self.probability(cols, index, a))
                .collect::<Vec<_>>();
            if let Some(weight) = share {
                for (rate, p) in rates.iter_mut().zip(&policy) {
                    *rate += weight * p;
                }
            }
            hands.push(Hand {
                index,
                cards: c.cards,
                share,
                opposing_mass: opposing[index],
                lock: if g.locks().is_empty() {
                    None
                } else {
                    g.locks().get(cols, index)
                },
                policy,
            });
        }
        Ok(Decision {
            seat,
            board_chance: board_mass / g.mass() / g.cards().paths_per_deal(board.len()) as f64,
            reach: (board_mass > 0.).then(|| (mass / board_mass).min(1.)),
            rates: (mass > 0.).then_some(rates),
            hands,
        })
    }
}

pub struct Support {
    pub(super) possible: Vec<bool>,
    pub(super) opposing: Vec<f64>,
    pub(super) board_mass: f64,
}

pub trait Condition {
    fn support(
        &self,
        seat: usize,
        board: &[Card],
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Support, String>;
}

impl Condition for super::game::Dense {
    fn support(
        &self,
        seat: usize,
        board: &[Card],
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Support, String> {
        let mask = board.iter().fold(0u64, |m, &c| m | (1 << c));
        let mut possible = vec![false; reach[seat].len()];
        let mut opposing = vec![0.; reach[seat].len()];
        let mut board_mass = 0.;
        let ranges = &self.ranks.cards.hands;
        let x = (seat + 1) % 3;
        let y = (seat + 2) % 3;
        for (i, t) in self.ranks.deals.iter().enumerate() {
            if i % 4096 == 0 {
                check(cancel)?;
            }
            if self.masks[i] & mask != 0 {
                continue;
            }
            let ids = t.map(usize::from);
            if initial.is_some_and(|r| (0..3).any(|p| r[p][ids[p]] == 0.)) {
                continue;
            }
            let h = ids[seat];
            possible[h] = true;
            opposing[h] += reach[x][ids[x]] * reach[y][ids[y]];
            board_mass += [0, 1, 2]
                .iter()
                .map(|&s| {
                    initial.map_or_else(|| f64::from(ranges[s][ids[s]].weight), |r| r[s][ids[s]])
                })
                .product::<f64>();
        }
        Ok(Support {
            possible,
            opposing,
            board_mass,
        })
    }
}
