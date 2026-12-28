pub(super) mod price;

use super::{Action, COLUMNS, Decision, Fixed, Hand, Next, NodeKind, Position, Trainer, update};
use crate::{
    equity::runouts::{Index, Runouts},
    postflop::{sharing::Cursor, train::Tables},
};
use chop_solver::cards::Card;

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "inconsistent live policy layout";

#[derive(Clone)]
pub(super) struct Path<'a> {
    trainer: &'a Trainer,
    id: usize,
    sums: &'a [f32],
    cursor: Option<Cursor<'a>>,
    index: Index,
    // Only the storage cursor is canonical. Reaches and the ledger stay physical.
    board: Vec<Card>,
    reach: [Vec<f64>; 2],
    // Fixed::apply checks the minimum positive locked reach. Preserve the
    // trainer's per-action f32 rounding for that check alone.
    lock_reach: Option<[Vec<f32>; 2]>,
    denominator: f64,
    total: [f32; 2],
    street: [f32; 2],
    before_street: [f32; 2],
}

fn product(x: f64, y: f64) -> Result<f64> {
    let p = x * y;
    if !p.is_finite() || (p == 0. && x > 0. && y > 0.) {
        return Err("live reach outside f64 precision");
    }
    Ok(p)
}

impl<'a> Path<'a> {
    pub(super) fn new(trainer: &'a Trainer) -> Self {
        let mut board = Vec::with_capacity(5);
        board.extend_from_slice(trainer.layout.board());
        Self {
            trainer,
            id: 0,
            sums: &trainer.sums,
            cursor: trainer.sharing.as_ref().map(|plan| plan.root()),
            index: Runouts::ROOT,
            board,
            reach: trainer
                .initial
                .each_ref()
                .map(|r| r.iter().copied().map(f64::from).collect()),
            lock_reach: (!trainer.layout.locks.is_empty()).then(|| trainer.initial.clone()),
            denominator: trainer.mass,
            total: [0.; 2],
            street: [0.; 2],
            before_street: [0.; 2],
        }
    }

    fn node(&self) -> &'a NodeKind {
        &self.trainer.layout.nodes()[self.id].kind
    }

    fn policy(&self, player: usize, count: usize, cells: usize) -> Result<Vec<f32>> {
        let n = self.reach[player].len();
        if !(1..=COLUMNS).contains(&count) || cells != if count == 1 { 0 } else { n * count } {
            return Err(INVALID);
        }
        let mut out = vec![0.; n * count];
        update::policy(n, self.sums.get(..cells).ok_or(INVALID)?, &mut out);
        if let Some(lock) = Fixed::at(&self.trainer.layout.locks, self.id) {
            let parent = self.lock_reach.as_ref().ok_or(INVALID)?;
            lock.apply(&mut out, &parent[player], false)?;
        }
        Ok(out)
    }

    fn cells(&self, id: usize) -> usize {
        self.cursor
            .map_or_else(|| self.trainer.layout.nodes()[id].cells, |c| c.cells(id))
    }

    pub(super) fn act(&mut self, seat: usize, action: Action) -> Result<()> {
        let NodeKind::Decision {
            player,
            actions,
            own_cells,
        } = self.node()
        else {
            return Err("no player acts at this point in the live line");
        };
        if seat != *player {
            return Err("wrong live actor");
        }
        let column = actions
            .iter()
            .position(|b| b.action == action)
            .ok_or("action or amount is not legal here")?;
        let policy = self.policy(seat, actions.len(), *own_cells)?;
        self.follow(seat, actions, *own_cells, column, &policy)
    }

    fn follow(
        &mut self,
        seat: usize,
        actions: &[crate::postflop::Branch],
        own_cells: usize,
        column: usize,
        policy: &[f32],
    ) -> Result<()> {
        let action = actions[column].action;
        let n = self.reach[seat].len();
        let frequencies = &policy[column * n..(column + 1) * n];
        for (i, x) in self.reach[seat].iter_mut().enumerate() {
            let row = self.cursor.map_or(i, |c| c.row(seat, i));
            *x = product(*x, f64::from(frequencies[row]))?;
        }
        if let Some(parent) = &mut self.lock_reach {
            // Locks are opening-street only, always in physical row order.
            for (w, p) in parent[seat].iter_mut().zip(frequencies) {
                *w *= p;
            }
        }
        self.total[seat] += action.amount - self.street[seat];
        self.street[seat] = action.amount;
        let offset = own_cells
            + actions[..column]
                .iter()
                .map(|b| self.cells(b.child))
                .sum::<usize>();
        self.id = actions[column].child;
        self.sums = self
            .sums
            .get(offset..offset + self.cells(self.id))
            .ok_or(INVALID)?;

        Ok(())
    }

    pub(super) fn deal(&mut self, card: Card, check: &impl Fn() -> Result<()>) -> Result<()> {
        if let NodeKind::Chance { child, .. } = self.node()
            && self.all_in(*child)
        {
            return Err("the live hand ended with a called all-in");
        }
        self.advance_card(card)?;
        let ranges = self.trainer.layout.ranges();
        // Existence is enough here. Only the requested position
        // needs a full sum over legal pairs.
        let [oop, ip] = ranges;
        for (hand, &own) in oop.iter().zip(&self.reach[0]) {
            check()?;
            if own > 0.
                && ip
                    .iter()
                    .zip(&self.reach[1])
                    .any(|(other, &w)| w > 0. && !hand.overlaps(other))
            {
                return Ok(());
            }
        }

        Err("dealt card has no reached private deal")
    }

    // Pricing also visits runouts after a called shove or a pure action
    // with zero observed reach. Only a user-selected deal needs the
    // positive public reach check in deal().
    fn advance_card(&mut self, card: Card) -> Result<()> {
        let NodeKind::Chance {
            child,
            stride,
            denominator,
            ..
        } = self.node()
        else {
            return Err("no card can be dealt at this point in the live line");
        };
        if card >= 52 || self.board.contains(&card) {
            return Err("invalid or repeated live card");
        }
        let (ordinal, representative, span) = if let Some(cursor) = self.cursor {
            let edge = cursor.deal(self.id, card).ok_or(INVALID)?;
            self.cursor = Some(edge.next);
            (edge.ordinal, edge.card, edge.span)
        } else {
            let i = card as usize - self.board.iter().filter(|&&c| c < card).count();
            (i, card, i * stride..(i + 1) * stride)
        };
        if let Tables::Full(all) = &self.trainer.runouts {
            self.index = all
                .children(self.index)
                .get(ordinal)
                .filter(|edge| edge.card == representative)
                .ok_or(INVALID)?
                .index;
        }
        self.id = *child;
        self.sums = self.sums.get(span).ok_or(INVALID)?;
        self.lock_reach = None;
        self.board.push(card);
        self.before_street = self.total;
        self.street = [0.; 2];
        self.denominator *= *denominator as f64;
        let ranges = self.trainer.layout.ranges();
        for (range, weights) in ranges.into_iter().zip(&mut self.reach) {
            for (hand, w) in range.iter().zip(weights) {
                if hand.holds(card) {
                    *w = 0.;
                }
            }
        }
        Ok(())
    }

    // A called shove skips future betting entirely. Check-through streets
    // still have real decisions, even when their strategy span is empty.
    fn all_in(&self, child: usize) -> bool {
        !matches!(
            self.trainer.layout.nodes()[child].kind,
            NodeKind::Decision { .. }
        )
    }

    // Direct positive sums preserve small disjoint tails even when all
    // high-weight opponents hold a blocker.
    fn mass(
        &self,
        player: usize,
        omit: Option<Card>,
        check: &impl Fn() -> Result<()>,
        mut visit: impl FnMut(usize, f64, f64),
    ) -> Result<f64> {
        let ranges = self.trainer.layout.ranges();
        let mut total = 0.;
        for (i, hand) in ranges[player].iter().enumerate() {
            check()?;
            if self.board.iter().any(|&c| hand.holds(c)) || omit.is_some_and(|c| hand.holds(c)) {
                continue;
            }
            let compatible = ranges[1 - player]
                .iter()
                .zip(&self.reach[1 - player])
                .filter(|(other, _)| !hand.overlaps(other) && !omit.is_some_and(|c| other.holds(c)))
                .fold(0., |sum, (_, w)| sum + w);
            let joint = product(self.reach[player][i], compatible)?;
            total += joint;
            visit(i, compatible, joint);
        }
        Ok(total)
    }

    // A live pair can hold each card at most once. Sum its two seat
    // marginals, then divide surviving mass by the legal private fanout.
    fn chance(
        &self,
        denominator: usize,
        check: &impl Fn() -> Result<()>,
    ) -> Result<(f64, Vec<(Card, f64)>)> {
        let mut held = [0.; 52];
        let ranges = self.trainer.layout.ranges();
        let mut count = |player: usize| {
            self.mass(player, None, check, |i, _, joint| {
                for card in ranges[player][i].cards {
                    held[card as usize] += joint;
                }
            })
        };
        let mass = count(0)?;
        count(1)?;
        let mut cards = Vec::with_capacity(52);
        for card in 0..52 {
            if self.board.contains(&card) || mass == 0. {
                continue;
            }
            let mut legal = mass - held[card as usize];
            // Like navigation::distribution, avoid subtracting nearly equal masses.
            if legal <= 0.01 * mass {
                legal = self.mass(0, Some(card), check, |_, _, _| {})?;
            }
            if legal > 0. {
                let probability = legal / mass / denominator as f64;
                if probability == 0. {
                    return Err("live card probability below f64 precision");
                }
                cards.push((card, probability));
            }
        }
        Ok((mass, cards))
    }

    fn row(&self, player: usize, i: usize) -> usize {
        self.cursor.map_or(i, |c| c.row(player, i))
    }

    fn source(&self, player: usize, i: usize, cells: usize) -> (bool, bool) {
        let locked = Fixed::at(&self.trainer.layout.locks, self.id).is_some_and(|l| l.covers(i));
        let row = self.row(player, i);
        let fallback = !locked
            && cells != 0
            && self.sums[..cells]
                .chunks_exact(self.reach[player].len())
                .all(|col| col[row] <= 0.);
        (locked, fallback)
    }

    pub(super) fn position(self, check: &impl Fn() -> Result<()>) -> Result<Position> {
        let spot = self.trainer.layout.tree().spot();
        let scale = 1. / self.denominator;
        let (mass, next) = match *self.node() {
            NodeKind::Decision {
                player,
                ref actions,
                own_cells,
            } => {
                let range = self.trainer.layout.ranges()[player];
                let policy = self.policy(player, actions.len(), own_cells)?;
                let mut d = Decision {
                    player,
                    actions: actions.iter().map(|a| a.action).collect(),
                    hands: Vec::with_capacity(range.len()),
                    policy: Vec::with_capacity(policy.len()),
                };
                let mass = self.mass(player, None, check, |i, compatible, joint| {
                    let row = self.row(player, i);
                    d.policy
                        .extend(policy.chunks_exact(range.len()).map(|col| col[row]));
                    let (locked, uniform_fallback) = self.source(player, i, own_cells);
                    d.hands.push(Hand {
                        cards: range[i].cards,
                        locked,
                        uniform_fallback,
                        own_reach: self.reach[player][i],
                        compatible_reach: compatible,
                        joint_probability: joint,
                    });
                })?;
                for hand in &mut d.hands {
                    hand.joint_probability = product(hand.joint_probability, scale)?;
                }
                (mass, Next::Decision(d))
            }
            NodeKind::Chance {
                next,
                denominator,
                child,
                ..
            } if !self.all_in(child) => {
                let (mass, cards) = self.chance(denominator, check)?;
                (
                    mass,
                    Next::Chance {
                        street: next,
                        cards,
                    },
                )
            }
            ref terminal => {
                let next = match *terminal {
                    NodeKind::Fold { folder, .. } => Next::Fold { folder },
                    _ => Next::Showdown,
                };
                (self.mass(0, None, check, |_, _, _| {})?, next)
            }
        };
        Ok(Position {
            board: self.board,
            pot: spot.pot + self.total[0] + self.total[1],
            behind: self.total.map(|paid| spot.stack - paid),
            total: self.total,
            street: self.street,
            probability: product(mass, scale)?,
            next,
        })
    }
}
