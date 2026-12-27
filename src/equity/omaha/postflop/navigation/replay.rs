use super::{Branch, Explorer, Holding, Next, Position, Step};
use crate::{
    equity::omaha::deals::{Seat, Street},
    pot_limit::{Kind, Node},
};
use chop_solver::cards::Card;
use std::ops::Range;

// The latest action of each seat gives its whole sequence probability:
// the reported own reach just before the action times its policy entry.
struct Line<'a> {
    node: Node<'a>,
    board: &'a [Card],
    worlds: Range<usize>,
    last: [Option<(Branch, usize)>; 2],
}

// An exact power of two buys 900 exponent bits for tiny products and
// still leaves room for u32 payouts summed over at most 2^20 worlds.
const SCALE: f64 = f64::from_bits((1023 + 900) << 52);
const UNDERFLOW: &str = "A positive line probability is too small to represent.";

#[derive(Clone, Copy, Default)]
struct Sum {
    value: f64,
    correction: f64,
}

impl Sum {
    fn add(&mut self, x: f64) {
        let next = self.value + x;
        let (large, small) = if self.value.abs() >= x.abs() {
            (self.value, x)
        } else {
            (x, self.value)
        };
        self.correction += (large - next) + small;
        self.value = next;
    }

    fn total(self) -> f64 {
        self.value + self.correction
    }
}

fn share(mass: f64, total: f64) -> Result<f64, &'static str> {
    let p = mass / total;
    if p == 0. && mass > 0. {
        return Err(UNDERFLOW);
    }
    Ok(p)
}

impl Explorer {
    fn follow(&self, steps: &[Step]) -> Result<Line<'_>, &'static str> {
        let all = self.deals.worlds();
        let mut worlds = 0..all.len();
        let mut visible = self.deals.start() as usize;
        let mut last = [None; 2];
        let mut node = self.betting.tree().root();
        for &step in steps {
            let Kind::Decision(actor) = node.kind() else {
                return Err("The hand has ended.");
            };
            if visible < node.board_len() {
                let Step::Deal(card) = step else {
                    return Err("Deal the next public card before acting.");
                };
                // The plan is sorted by ordered board, so each prefix is contiguous.
                let slice = &all[worlds.clone()];
                let first = slice.partition_point(|w| w.board(Street::River)[visible] < card);
                let end = slice.partition_point(|w| w.board(Street::River)[visible] <= card);
                if first == end {
                    return Err("No legal deal contains this card here.");
                }
                worlds.end = worlds.start + end;
                worlds.start += first;
                visible += 1;
            } else {
                let Step::Play(seat, action) = step else {
                    return Err("Choose a betting action before dealing.");
                };
                if seat != actor {
                    return Err("Seat is not next to act.");
                }
                let (column, (_, child)) = node
                    .choices()
                    .enumerate()
                    .find(|(_, (a, _))| *a == action)
                    .ok_or("Action unavailable at this node.")?;
                last[seat] = Some((self.nodes[node.index()].unwrap(), column));
                node = child;
            }
        }
        let board = &all[worlds.start].board(Street::River)[..visible];
        Ok(Line {
            node,
            board,
            worlds,
            last,
        })
    }

    fn row(&self, b: Branch, world: usize) -> (usize, &[f64]) {
        let i = self.local[b.slot][world] as usize;
        let start = b.first.cell + b.width * i;
        (
            b.first.row + i,
            &self.solution.strategy[start..start + b.width],
        )
    }

    // Weight worlds once. Neither a hand selected for inspection nor the
    // eventual showdown order belongs in the likelihood of the public line.
    fn visit(&self, line: &Line<'_>, mut add: impl FnMut(usize, f64)) -> Result<f64, &'static str> {
        let mut total = Sum::default();
        for i in line.worlds.clone() {
            let mut mass = self.deals.worlds()[i].probability * SCALE;
            for &(branch, column) in line.last.iter().flatten() {
                let (row, policy) = self.row(branch, i);
                let own = self.solution.report.row(row).unwrap().own_reach;
                let next = mass * own * policy[column];
                if next == 0. && mass > 0. && own > 0. && policy[column] > 0. {
                    return Err(UNDERFLOW);
                }
                mass = next;
            }
            total.add(mass);
            add(i, mass);
        }
        if total.total() == 0. {
            return Err("The trained strategy never reaches this line.");
        }
        Ok(total.total())
    }

    fn decision(&self, line: &Line<'_>, seat: usize) -> Result<(Next<'_>, f64), &'static str> {
        let actor = [Seat::Oop, Seat::Ip][seat];
        let combos = self.deals.hands(actor);
        let mut weights = vec![(None, Sum::default()); combos.len()];
        let total = self.visit(line, |i, mass| {
            let hand = self.deals.worlds()[i].hand(actor);
            let (representative, weight) = &mut weights[hand.index as usize];
            *representative = Some(i);
            weight.add(mass);
        })?;
        let b = self.nodes[line.node.index()].unwrap();
        let mut mix = vec![Sum::default(); b.width];
        let mut hands = Vec::with_capacity(combos.len());
        for (&combo, (world, weight)) in combos.iter().zip(weights) {
            let Some(i) = world else { continue };
            let (row, policy) = self.row(b, i);
            for (sum, p) in mix.iter_mut().zip(policy) {
                sum.add(weight.total() * p);
            }
            hands.push(Holding {
                combo,
                share: share(weight.total(), total)?,
                policy,
                metrics: self.solution.report.row(row).unwrap(),
            });
        }
        let mut actions = Vec::with_capacity(b.width);
        for ((a, _), sum) in line.node.choices().zip(mix) {
            actions.push((a, share(sum.total(), total)?));
        }
        Ok((
            Next::Act {
                seat,
                actions,
                hands,
            },
            total,
        ))
    }

    /// Replay from the original board. Reject out-of-order steps, impossible
    /// cards, unsupported lines and positive reaches below f64 representation.
    /// One scan of the matching worlds with at most two previous decisions
    /// per world and one current strategy lookup per compatible holding.
    /// Scratch and output scale with holdings (at most 1024), actions (7)
    /// and cards (52). No per-world or history-sized allocations.
    pub fn replay(&self, steps: &[Step]) -> Result<Position<'_>, &'static str> {
        let line = self.follow(steps)?;
        let node = line.node;
        let (next, total) = match node.kind() {
            Kind::Decision(_) if line.board.len() < node.board_len() => {
                let mut by_card = [Sum::default(); 52];
                let total = self.visit(&line, |i, mass| {
                    let card = self.deals.worlds()[i].board(Street::River)[line.board.len()];
                    by_card[card as usize].add(mass);
                })?;
                let mut cards = Vec::with_capacity(52);
                for (card, sum) in by_card.into_iter().enumerate() {
                    if sum.total() > 0. {
                        cards.push((card as Card, share(sum.total(), total)?));
                    }
                }
                (Next::Deal(cards), total)
            }
            Kind::Decision(seat) => self.decision(&line, seat)?,
            Kind::Fold { folder } => {
                let total = self.visit(&line, |_, _| {})?;
                let net = node
                    .net(std::cmp::Ordering::Equal)?
                    .map(|ticks| ticks as f64);
                (Next::Fold { folder, net }, total)
            }
            Kind::Showdown => {
                let mut sums = [Sum::default(); 2];
                let total = self.visit(&line, |i, mass| {
                    let net = node.net(self.deals.worlds()[i].order).unwrap();
                    for (sum, ticks) in sums.iter_mut().zip(net) {
                        sum.add(mass * ticks as f64);
                    }
                })?;
                let net = sums.map(|s| s.total() / total);
                (Next::Showdown { net }, total)
            }
        };
        Ok(Position {
            node: node.index(),
            board: line.board,
            reach: share(total, SCALE)?,
            pot: node.pot(),
            behind: node.behind(),
            committed: node.committed(),
            bets: node.bets(),
            next,
        })
    }
}
