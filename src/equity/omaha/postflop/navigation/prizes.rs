use super::super::{PrizeHand, PrizeProgress, PrizeSolution, PrizeTrainOptions};
use super::replay::{Sum, View};
use super::{Betting, Holding, Layout, Limits, Position, Prepared, Step, UpdateOrder, deals};
use crate::{
    icm::postflop::{self, Table},
    pot_limit::{Action, Kind},
};
use chop_solver::cards::Card;
use std::{cmp::Ordering, sync::atomic::AtomicBool};

/// The layout and price cache have separate construction budgets. Training
/// includes both retained allocations and measures gains in payout units.
#[derive(Clone, Copy, Debug)]
pub struct PrizeOptions {
    pub layout: Limits,
    pub cache: postflop::Limits,
    pub training: PrizeTrainOptions,
    pub order: UpdateOrder,
}

impl Default for PrizeOptions {
    fn default() -> Self {
        Self {
            layout: Limits::default(),
            cache: postflop::Limits::default(),
            training: PrizeTrainOptions::default(),
            order: UpdateOrder::Simultaneous,
        }
    }
}

pub type PrizePosition<'a> = Position<'a, PrizeNext<'a>>;
pub type PrizeHolding<'a> = Holding<'a, PrizeHand<'a>>;

/// OOP then IP. Net ticks start at the spot and include the starting pot.
/// Prize changes use expected tournament prizes from before the hand.
#[derive(Debug)]
pub enum PrizeNext<'a> {
    Act {
        seat: usize,
        /// Marginal probabilities in the same order as every holding's policy.
        actions: Vec<(Action, f64)>,
        hands: Vec<PrizeHolding<'a>>,
    },
    Deal(Vec<(Card, f64)>),
    /// Known settlement, including any refund.
    Fold {
        folder: usize,
        net: [f64; 2],
        change: [f64; 2],
    },
    /// Conditional expectations over private cards and any undealt runout.
    /// Each win, tie and loss is priced before averaging.
    Showdown {
        net: [f64; 2],
        change: [f64; 2],
    },
}

/// A trained tournament policy and the original tree, deals and prices.
/// The solver's scratch, group views and regret arrays are released after training.
pub struct PrizeExplorer {
    layout: Layout,
    solution: PrizeSolution,
    options: PrizeOptions,
    offsets: Vec<[u32; 3]>,
    prices: Vec<postflop::Seat>,
}

impl PrizeExplorer {
    /// Train once on a worker and move the result back to the caller.
    /// The ledger must match the pot and stacks behind. Budgets exclude
    /// the supplied betting tree, deal plan and ledger. Cancellation returns Ok(None).
    pub fn solve(
        betting: Betting,
        deals: deals::Plan,
        table: &Table,
        options: PrizeOptions,
        cancel: &AtomicBool,
        notify: impl FnMut(PrizeProgress) + Send,
    ) -> Result<Option<Self>, String> {
        let Some(game) = Prepared::new(&betting, &deals, options.layout, cancel)? else {
            return Ok(None);
        };
        let Some(evaluator) = game.prizes(table, options.cache, cancel)? else {
            return Ok(None);
        };
        let trained = match options.order {
            UpdateOrder::Simultaneous => evaluator.train(options.training, cancel, notify),
            UpdateOrder::Alternating => {
                evaluator.train_alternating(options.training, cancel, notify)
            }
        }?;
        let Some(solution) = trained else {
            return Ok(None);
        };
        let (offsets, prices) = evaluator.into_cache().into_parts();
        let nodes = game.nodes;
        let local = game.indexes.map(|index| index.local);
        Ok(Some(Self {
            layout: Layout {
                betting,
                deals,
                nodes,
                local,
            },
            solution,
            options,
            offsets,
            prices,
        }))
    }

    pub fn solution(&self) -> &PrizeSolution {
        &self.solution
    }
    pub fn options(&self) -> PrizeOptions {
        self.options
    }

    fn changes(&self, node: usize, order: Ordering) -> [f64; 2] {
        let first = self.offsets[node][(order as i8 + 1) as usize] as usize;
        [self.prices[first].change, self.prices[first + 1].change]
    }

    /// Replay a public prefix as in [super::Explorer::replay]. Select a
    /// holding from the returned hands without conditioning the public line.
    pub fn replay(&self, steps: &[Step]) -> Result<PrizePosition<'_>, &'static str> {
        let metrics = |r| self.solution.report.row(r).unwrap();
        let view = View {
            layout: &self.layout,
            strategy: &self.solution.strategy,
            own: |r| metrics(r).own_reach,
        };
        let line = view.follow(steps)?;
        let node = line.node;
        let (next, total) = match node.kind() {
            Kind::Decision(_) if line.board.len() < node.board_len() => {
                view.deal(&line, PrizeNext::Deal)?
            }
            Kind::Decision(seat) => {
                view.decision(&line, seat, metrics, |actions, hands| PrizeNext::Act {
                    seat,
                    actions,
                    hands,
                })?
            }
            Kind::Fold { folder } => {
                let total = view.visit(&line, |_, _| {})?;
                let net = node.net(Ordering::Equal)?.map(|v| v as f64);
                let change = self.changes(node.index(), Ordering::Equal);
                (
                    PrizeNext::Fold {
                        folder,
                        net,
                        change,
                    },
                    total,
                )
            }
            Kind::Showdown => {
                let mut weights = [Sum::default(); 3];
                let total = view.visit(&line, |i, mass| {
                    let order = self.layout.deals.worlds()[i].order;
                    weights[(order as i8 + 1) as usize].add(mass);
                })?;
                let mut net = [Sum::default(); 2];
                let mut change = [Sum::default(); 2];
                for (weight, order) in
                    weights
                        .into_iter()
                        .zip([Ordering::Less, Ordering::Equal, Ordering::Greater])
                {
                    let mass = weight.total();
                    if mass == 0. {
                        continue;
                    }
                    let ticks = node.net(order)?;
                    let prize = self.changes(node.index(), order);
                    for seat in 0..2 {
                        net[seat].add(mass * ticks[seat] as f64);
                        change[seat].add(weighted(prize[seat], mass, total)?);
                    }
                }
                let net = net.map(|v| v.total() / total);
                let change = change.map(Sum::total);
                (PrizeNext::Showdown { net, change }, total)
            }
        };
        line.position(next, total)
    }
}

// A scaled mass times a large prize can overflow. Dividing mass by
// total first can erase a rare outcome with a representable contribution.
fn weighted(value: f64, mass: f64, total: f64) -> Result<f64, &'static str> {
    let amount = if mass == total {
        value
    } else if total >= 1. && value.abs() > 1. {
        mass / (total / value)
    } else {
        mass / total * value
    };
    if !amount.is_finite() || (amount == 0. && value != 0.) {
        return Err("Rescale prizes or deal weights to represent the expected change.");
    }
    Ok(amount)
}
