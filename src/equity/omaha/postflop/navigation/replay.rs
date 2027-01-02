use super::{Branch, Explorer, Holding, Layout, Next, Position, Step};
use crate::{
    equity::omaha::deals::{Seat, Street},
    pot_limit::{Kind, Node},
};
use chop_solver::cards::Card;
use std::{ops::Range, sync::Arc};

// Each immutable solution keeps just the last public distribution. A betting
// node has a unique action path. The board prefix selects a contiguous
// interval of worlds and its length distinguishes skipped betting streets.
pub(super) struct Distribution {
    node: usize,
    visible: usize,
    worlds: Range<usize>,
    rows: Vec<(Option<usize>, Sum)>,
    total: f64,
}

pub(super) struct View<'a, F> {
    pub layout: &'a Layout,
    pub strategy: &'a [f64],
    pub own: F,
}

// The latest action of each seat gives its whole sequence probability:
// the reported own reach just before the action times its policy entry.
pub(super) struct Line<'a> {
    pub node: Node<'a>,
    pub board: &'a [Card],
    pub(super) worlds: Range<usize>,
    last: [Option<(Branch, usize)>; 2],
}

// An exact power of two buys 900 exponent bits for tiny products and
// still leaves room for u32 payouts summed over a u32-indexed set of worlds.
const SCALE: f64 = f64::from_bits((1023 + 900) << 52);
const UNDERFLOW: &str = "A positive line probability is too small to represent.";

#[derive(Clone, Copy, Default)]
pub(super) struct Sum {
    value: f64,
    correction: f64,
}

impl Sum {
    pub fn add(&mut self, x: f64) {
        let next = self.value + x;
        let (large, small) = if self.value.abs() >= x.abs() {
            (self.value, x)
        } else {
            (x, self.value)
        };
        self.correction += (large - next) + small;
        self.value = next;
    }

    pub fn total(self) -> f64 {
        self.value + self.correction
    }
}

pub(super) fn share(mass: f64, total: f64) -> Result<f64, &'static str> {
    let p = mass / total;
    if p == 0. && mass > 0. {
        return Err(UNDERFLOW);
    }
    Ok(p)
}

impl<'a, F: Fn(usize) -> f64> View<'a, F> {
    pub fn follow(&self, steps: &[Step]) -> Result<Line<'a>, &'static str> {
        let all = self.layout.deals.worlds();
        let mut worlds = 0..all.len();
        let mut visible = self.layout.deals.start() as usize;
        let mut last = [None; 2];
        let mut node = self.layout.betting.tree().root();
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
                last[seat] = Some((self.layout.nodes[node.index()].unwrap(), column));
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

    pub(super) fn row(&self, b: Branch, world: usize) -> (usize, &'a [f64]) {
        let i = self.layout.local[b.slot][world] as usize;
        let start = b.first.cell + b.width * i;
        (b.first.row + i, &self.strategy[start..start + b.width])
    }

    // Weight worlds once. Neither a hand selected for inspection nor the
    // eventual showdown order belongs in the likelihood of the public line.
    pub fn visit(
        &self,
        line: &Line<'_>,
        mut add: impl FnMut(usize, f64),
    ) -> Result<f64, &'static str> {
        let mut total = Sum::default();
        for i in line.worlds.clone() {
            let mut mass = self.layout.deals.worlds()[i].probability * SCALE;
            for &(branch, column) in line.last.iter().flatten() {
                let (row, policy) = self.row(branch, i);
                let own = (self.own)(row);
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

    fn distribution(
        &self,
        line: &Line<'_>,
        seat: Option<Seat>,
    ) -> Result<Arc<Distribution>, &'static str> {
        let node = line.node.index();
        let visible = line.board.len();
        let cache = &self.layout.latest;
        if let Ok(guard) = cache.lock()
            && let Some(d) = guard.as_ref()
            && d.node == node
            && d.visible == visible
            && d.worlds == line.worlds
        {
            return Ok(Arc::clone(d));
        }

        // A reader may be following a different line on another thread.
        // Only lock during lookup and publication, never over a scan.
        let deals = &self.layout.deals;
        let count = seat.map_or(52, |who| deals.hands(who).len());
        let mut rows = vec![(None, Sum::default()); count];
        let total = self.visit(line, |i, mass| {
            let w = &deals.worlds()[i];
            let index = match seat {
                Some(who) => w.hand(who).index as usize,
                None => w.board(Street::River)[visible] as usize,
            };
            rows[index].0 = Some(i);
            rows[index].1.add(mass);
        })?;
        let d = Arc::new(Distribution {
            node,
            visible,
            worlds: line.worlds.clone(),
            rows,
            total,
        });
        if let Ok(mut guard) = cache.lock() {
            *guard = Some(Arc::clone(&d));
        }
        Ok(d)
    }

    pub fn decision<M, N>(
        &self,
        line: &Line<'_>,
        seat: usize,
        metrics: impl Fn(usize) -> M,
        act: impl FnOnce(Vec<(crate::pot_limit::Action, f64)>, Vec<Holding<'a, M>>) -> N,
    ) -> Result<(N, f64), &'static str> {
        let actor = [Seat::Oop, Seat::Ip][seat];
        let combos = self.layout.deals.hands(actor);
        let d = self.distribution(line, Some(actor))?;
        let total = d.total;
        let b = self.layout.nodes[line.node.index()].unwrap();
        let mut mix = vec![Sum::default(); b.width];
        let mut hands = Vec::with_capacity(combos.len());
        for (&combo, (world, weight)) in combos.iter().zip(d.rows.iter().copied()) {
            let Some(i) = world else { continue };
            let (row, policy) = self.row(b, i);
            for (sum, p) in mix.iter_mut().zip(policy) {
                sum.add(weight.total() * p);
            }
            hands.push(Holding {
                combo,
                share: share(weight.total(), total)?,
                policy,
                metrics: metrics(row),
            });
        }
        let mut actions = Vec::with_capacity(b.width);
        for ((a, _), sum) in line.node.choices().zip(mix) {
            actions.push((a, share(sum.total(), total)?));
        }
        Ok((act(actions, hands), total))
    }

    pub fn deal<N>(
        &self,
        line: &Line<'_>,
        deal: impl FnOnce(Vec<(Card, f64)>) -> N,
    ) -> Result<(N, f64), &'static str> {
        let d = self.distribution(line, None)?;
        let total = d.total;
        let mut cards = Vec::with_capacity(52);
        for (card, (_, sum)) in d.rows.iter().enumerate() {
            if sum.total() > 0. {
                cards.push((card as Card, share(sum.total(), total)?));
            }
        }
        Ok((deal(cards), total))
    }
}

impl<'a> Line<'a> {
    pub fn position<N>(self, next: N, total: f64) -> Result<Position<'a, N>, &'static str> {
        let node = self.node;
        Ok(Position {
            node: node.index(),
            board: self.board,
            reach: share(total, SCALE)?,
            pot: node.pot(),
            behind: node.behind(),
            committed: node.committed(),
            bets: node.bets(),
            next,
        })
    }
}

impl Explorer {
    pub(super) fn chip_view(&self) -> View<'_, impl Fn(usize) -> f64> {
        View {
            layout: &self.layout,
            strategy: &self.solution.strategy,
            own: |r| self.solution.report.row(r).unwrap().own_reach,
        }
    }

    /// Replay from the original board. Reject out-of-order steps, impossible
    /// cards, unsupported lines and positive reaches below f64 representation.
    /// At most one scan of matching worlds with at most two previous decisions
    /// per world and one current strategy lookup per compatible holding.
    /// Repeated reads of a decision or deal reuse one distribution of up to
    /// 1024 hand weights or 52 card weights per explorer. Scratch and output scale with holdings (at most 1024), actions (7)
    /// and cards (52). No per-world or history-sized allocations.
    pub fn replay(&self, steps: &[Step]) -> Result<Position<'_>, &'static str> {
        let metrics = |r| self.solution.report.row(r).unwrap();
        let view = self.chip_view();
        let line = view.follow(steps)?;
        let node = line.node;
        let (next, total) = match node.kind() {
            Kind::Decision(_) if line.board.len() < node.board_len() => {
                view.deal(&line, Next::Deal)?
            }
            Kind::Decision(seat) => {
                view.decision(&line, seat, metrics, |actions, hands| Next::Act {
                    seat,
                    actions,
                    hands,
                })?
            }
            Kind::Fold { folder } => {
                let total = view.visit(&line, |_, _| {})?;
                let net = node
                    .net(std::cmp::Ordering::Equal)?
                    .map(|ticks| ticks as f64);
                (Next::Fold { folder, net }, total)
            }
            Kind::Showdown => {
                let mut sums = [Sum::default(); 2];
                let total = view.visit(&line, |i, mass| {
                    let net = node.net(self.layout.deals.worlds()[i].order).unwrap();
                    for (sum, ticks) in sums.iter_mut().zip(net) {
                        sum.add(mass * ticks as f64);
                    }
                })?;
                let net = sums.map(|s| s.total() / total);
                (Next::Showdown { net }, total)
            }
        };
        line.position(next, total)
    }
}
