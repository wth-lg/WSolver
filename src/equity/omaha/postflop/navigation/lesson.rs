//! Play one private hand against a frozen chip strategy. Keep the original
//! public prefix in the explorer. Dropping the lesson leaves that line intact.

#[cfg(test)]
mod tests;

use super::{
    Explorer, Step,
    deals::{Seat, Street},
    replay::Sum,
};
use crate::pot_limit::{Action, Kind, Node};
use chop_solver::cards::Card;
use std::{cmp::Ordering, sync::Arc};

/// Owns a reference to the exact solve that supplied the private deal.
/// Only [Self::view] is needed while playing.
pub struct Lesson {
    game: Arc<Explorer>,
    world: usize,
    seat: usize,
    start: usize,
    node: usize,
    events: Vec<Event>,
}

/// Public changes since launch, including the learner's actions.
/// Cost is the extra ticks paid now, even when the action names a raise total.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub step: Step,
    pub cost: u32,
}

/// OOP (0) then IP (1). All chip amounts are ticks before settlement.
/// Only a showdown reveals the opposing cards.
#[derive(Debug)]
pub struct View<'a> {
    pub seat: usize,
    pub hand: [Card; 4],
    pub board: &'a [Card],
    pub events: &'a [Event],
    pub pot: u32,
    pub behind: [u32; 2],
    /// Cumulative payments from the start of the spot.
    pub committed: [u32; 2],
    /// Payments this street.
    pub bets: [u32; 2],
    pub next: Next,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Legal choices in tree order with the additional cost of each.
    Act(Vec<(Action, u32)>),
    Fold {
        folder: usize,
        settlement: Settlement,
    },
    Showdown {
        opponent: [Card; 4],
        /// OOP compared to IP. Greater means OOP won.
        order: Ordering,
        settlement: Settlement,
    },
}

/// Sampled outcome in ticks. Net includes the starting pot and accounts
/// for refunds already. On ties OOP gets the odd tick.
#[derive(Debug, PartialEq, Eq)]
pub struct Settlement {
    pub refund: [u32; 2],
    pub net: [i64; 2],
}

/// Learner's choice at `view.events[event]`. No comparison after an
/// unsupported prefix, even if the evaluator has counterfactual values.
#[derive(Debug)]
pub struct Review {
    pub event: usize,
    pub reference: Option<Vec<Value>>,
}

/// Frozen strategy at this information set. EV uses all compatible opponents
/// and runouts under profile continuation, net ticks from the start of the spot.
#[derive(Debug)]
pub struct Value {
    pub action: Action,
    pub probability: f64,
    pub net_ev: f64,
}

fn unit(draw: f64) -> Result<f64, &'static str> {
    if (0.0..1.0).contains(&draw) {
        Ok(draw)
    } else {
        Err("Supply a draw in [0, 1).")
    }
}

// Select the first positive interval whose right edge exceeds the draw.
// Use the same compensated order as the total, including at the last edge.
fn interval(draw: f64, total: f64) -> impl FnMut(f64) -> bool {
    let mut sum = Sum::default();
    move |mass| {
        sum.add(mass);
        mass > 0. && (draw == 0. || draw < sum.total() / total)
    }
}

impl Explorer {
    /// Start at a reachable public decision, with its actor as the learner.
    /// Supply one independent uniform draw in [0, 1). Intervals follow
    /// [super::deals::Plan::worlds] order and include their left endpoint.
    /// Two scans of the matching worlds, constant scratch. No strategy copy.
    pub fn lesson(self: &Arc<Self>, prefix: &[Step], draw: f64) -> Result<Lesson, &'static str> {
        let draw = unit(draw)?;
        let view = self.chip_view();
        let line = view.follow(prefix)?;
        let Kind::Decision(seat) = line.node.kind() else {
            return Err("The hand has ended.");
        };
        if line.board.len() != line.node.board_len() {
            return Err("Deal the next public card before starting a lesson.");
        }
        let total = view.visit(&line, |_, _| {})?;
        let mut contains = interval(draw, total);
        let mut chosen = None;
        view.visit(&line, |world, mass| {
            if chosen.is_none() && contains(mass) {
                chosen = Some(world);
            }
        })?;
        let node = line.position((), total)?.node;
        Ok(Lesson {
            game: Arc::clone(self),
            world: chosen.ok_or("No compatible deal.")?,
            seat,
            start: node,
            node,
            events: Vec::new(),
        })
    }
}

fn visible(node: Node<'_>) -> usize {
    if node.kind() == Kind::Showdown {
        5
    } else {
        node.board_len()
    }
}

impl Lesson {
    fn at(&self, index: usize) -> Node<'_> {
        self.game.layout.betting.tree().node(index).unwrap()
    }

    fn cards(&self, seat: usize) -> [Card; 4] {
        let plan = &self.game.layout.deals;
        let id = plan.worlds()[self.world].hand([Seat::Oop, Seat::Ip][seat]);
        plan.hand(id).unwrap().cards
    }

    fn row(&self, node: Node<'_>) -> (usize, &[f64]) {
        self.game
            .chip_view()
            .row(self.game.layout.nodes[node.index()].unwrap(), self.world)
    }

    /// The current public line since launch and the learner's private cards.
    pub fn view(&self) -> View<'_> {
        let node = self.at(self.node);
        let world = &self.game.layout.deals.worlds()[self.world];
        let paid = node.committed();
        let settlement = |order| Settlement {
            refund: paid.map(|p| p - paid[0].min(paid[1])),
            net: node.net(order).unwrap(),
        };
        let next = match node.kind() {
            Kind::Decision(seat) => Next::Act(
                node.choices()
                    .map(|(a, child)| (a, child.committed()[seat] - paid[seat]))
                    .collect(),
            ),
            Kind::Fold { folder } => Next::Fold {
                folder,
                settlement: settlement(Ordering::Equal),
            },
            Kind::Showdown => Next::Showdown {
                opponent: self.cards(1 - self.seat),
                order: world.order,
                settlement: settlement(world.order),
            },
        };
        View {
            seat: self.seat,
            hand: self.cards(self.seat),
            board: &world.board(Street::River)[..visible(node)],
            events: &self.events,
            pot: node.pot(),
            behind: node.behind(),
            committed: paid,
            bets: node.bets(),
            next,
        }
    }

    /// Commit one legal move, then play to the next learner decision or end.
    /// Supply independent uniform draws in [0, 1), one per opponent decision.
    /// Uses the stored average, including any uniform rows supplied by training.
    /// Bad actions or draws leave the lesson unchanged. Draws already requested
    /// from the caller are consumed.
    pub fn play(
        &mut self,
        action: Action,
        mut draw: impl FnMut() -> f64,
    ) -> Result<(), &'static str> {
        let mut node = self.at(self.node);
        let mut edge = (action, node.play(self.seat, action)?);
        let board = self.game.layout.deals.worlds()[self.world].board(Street::River);
        // Publish only once every required opponent draw has succeeded.
        let mut events = Vec::new();
        while let Kind::Decision(actor) = node.kind() {
            let (choice, child) = edge;
            events.push(Event {
                step: Step::Play(actor, choice),
                cost: child.committed()[actor] - node.committed()[actor],
            });
            for &card in &board[visible(node)..visible(child)] {
                events.push(Event {
                    step: Step::Deal(card),
                    cost: 0,
                });
            }
            node = child;
            if node.kind() != Kind::Decision(1 - self.seat) {
                break;
            }
            let (_, policy) = self.row(node);
            let point = unit(draw())?;
            let mut total = Sum::default();
            for &p in policy {
                total.add(p);
            }
            let mut contains = interval(point, total.total());
            edge = node
                .choices()
                .zip(policy)
                .find_map(|(edge, &p)| contains(p).then_some(edge))
                .ok_or("No supported reply.")?;
        }
        self.node = node.index();
        self.events.extend(events);
        Ok(())
    }

    /// After settlement only, compare the learner's moves with the original
    /// profile. A zero-frequency move can be priced at a supported decision,
    /// but subsequent unsupported decisions receive no score.
    pub fn review(&self) -> Option<Vec<Review>> {
        if matches!(self.at(self.node).kind(), Kind::Decision(_)) {
            return None;
        }
        let mut node = self.at(self.start);
        let mut reviews = Vec::new();
        for (event, change) in self.events.iter().enumerate() {
            let Step::Play(seat, action) = change.step else {
                continue;
            };
            if seat == self.seat {
                let (index, policy) = self.row(node);
                let hand = self.game.solution.report.row(index).unwrap();
                let reference = hand.action_ev.filter(|_| hand.own_reach > 0.).map(|ev| {
                    node.choices()
                        .enumerate()
                        .map(|(i, (action, _))| Value {
                            action,
                            probability: policy[i],
                            net_ev: ev[i],
                        })
                        .collect()
                });
                reviews.push(Review { event, reference });
            }
            node = node.play(seat, action).unwrap();
        }
        Some(reviews)
    }
}
