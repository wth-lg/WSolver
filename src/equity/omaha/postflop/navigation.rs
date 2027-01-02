//! Inspect a trained PLO4 high game. Keep a list of public [Step]s in the
//! caller. Replay a shorter slice to go back or the empty slice to restart.
//! Holding selection never conditions public deals or the other seat's play.

pub mod breakdown;
pub mod lesson;
mod prizes;
mod replay;
mod river;

pub use prizes::{PrizeExplorer, PrizeHolding, PrizeNext, PrizeOptions, PrizePosition};
pub use river::{RiverComparison, RiverHand};

use super::{
    Betting, Branch, Hand, Limits, Method, Prepared, Progress, Solution, TrainOptions, deals,
};
use crate::{equity::omaha::Combo, pot_limit::Action};
use chop_solver::cards::Card;
use std::sync::atomic::AtomicBool;

/// A public action by OOP (0) or IP (1), or the next physical board card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Play(usize, Action),
    Deal(Card),
}

/// A snapshot borrows its visible board and strategy rows from the solved game.
#[derive(Debug)]
pub struct Position<'a, N = Next<'a>> {
    /// Betting prefix. Several deals can lead to the same betting node.
    pub node: usize,
    pub board: &'a [Card],
    /// Joint probability of these public actions and cards, conditional on
    /// the starting board and a legal deal from the two supplied ranges.
    pub reach: f64,
    /// Whole ticks before settlement, including any uncalled bet.
    pub pot: u32,
    pub behind: [u32; 2],
    /// Cumulative payments since the start of the spot.
    pub committed: [u32; 2],
    /// Street payments. RaiseTo names the new street total, Call the extra cost.
    pub bets: [u32; 2],
    pub next: N,
}

/// All net values are OOP then IP, in ticks from the start of the spot.
/// They include the starting pot and deduct new commitments after refunds.
#[derive(Debug)]
pub enum Next<'a> {
    Act {
        seat: usize,
        /// Legal actions and marginal probabilities in tree order.
        actions: Vec<(Action, f64)>,
        /// Compatible holdings in canonical order, including zero-share rows.
        hands: Vec<Holding<'a>>,
    },
    /// Positive-probability next cards given both hidden ranges and the line.
    /// Skipped streets still deal one card at a time before later decisions.
    Deal(Vec<(Card, f64)>),
    Fold {
        folder: usize,
        net: [f64; 2],
    },
    /// Includes any undealt runout in the expectation when betting is over,
    /// including called all-ins. No further steps are accepted.
    Showdown {
        net: [f64; 2],
    },
}

#[derive(Debug)]
pub struct Holding<'a, M = Hand<'a>> {
    pub combo: Combo,
    /// Probability of this holding conditional on the entire public prefix.
    pub share: f64,
    /// Same order as the actions, even for a hand with zero share.
    pub policy: &'a [f64],
    /// Profile action EVs are available only with opposing support.
    pub metrics: M,
}

/// Which strategies the two seats see during each training round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateOrder {
    /// Both seats respond to the strategies from the start of the round.
    Simultaneous,
    /// IP responds to the OOP strategy just updated in this round.
    Alternating,
}

/// Immutable ownership keeps the trained strategy paired with its original
/// betting tree, exact chance plan and per-seat, per-street row indices.
pub struct Explorer {
    layout: Layout,
    solution: Solution,
}

struct Layout {
    betting: Betting,
    deals: deals::Plan,
    nodes: Vec<Option<Branch>>,
    local: [Vec<u32>; 6],
    latest: std::sync::Mutex<Option<std::sync::Arc<replay::Distribution>>>,
}

impl Explorer {
    /// Move the inputs into a worker and return this value across the join.
    /// Uses [Prepared::new] and [Prepared::train] budgets and cancellation.
    /// Those budgets exclude the supplied tree and plan. At construction, retained heap
    /// arrays beyond those inputs move from the bounded layout and solution.
    pub fn solve(
        betting: Betting,
        deals: deals::Plan,
        limits: Limits,
        options: TrainOptions<impl Into<Method>>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Self>, String> {
        Self::solve_with_order(
            betting,
            deals,
            limits,
            options,
            UpdateOrder::Simultaneous,
            cancel,
            notify,
        )
    }

    /// Like [Self::solve], with an explicit seat update order. Alternating
    /// uses [Prepared::train_alternating] and its full work estimate.
    pub fn solve_with_order(
        betting: Betting,
        deals: deals::Plan,
        limits: Limits,
        options: TrainOptions<impl Into<Method>>,
        order: UpdateOrder,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress) + Send,
    ) -> Result<Option<Self>, String> {
        let Some(game) = Prepared::new(&betting, &deals, limits, cancel)? else {
            return Ok(None);
        };
        let solution = match order {
            UpdateOrder::Simultaneous => game.train(options, cancel, notify),
            UpdateOrder::Alternating => game.train_alternating(options, cancel, notify),
        }?;
        let Some(solution) = solution else {
            return Ok(None);
        };
        let nodes = game.nodes;
        let local = game.indexes.map(|index| index.local);
        Ok(Some(Self {
            layout: Layout {
                betting,
                deals,
                nodes,
                local,
                latest: Default::default(),
            },
            solution,
        }))
    }

    /// Whole-game measurements, completed rounds and stop reason.
    pub fn solution(&self) -> &Solution {
        &self.solution
    }
}

#[test]
fn only_the_betting_range_can_supply_a_river() -> Result<(), String> {
    use crate::pot_limit::{Action::*, Game, Menu, Round, Street};
    use Step::*;
    use chop_solver::cards::parse_card;

    let cancel = false.into();
    let round = Round {
        open: [
            Menu::default(),
            Menu {
                percent: vec![100],
                all_in: false,
            },
        ],
        ..Default::default()
    };
    let game = Game {
        start: Street::Turn,
        pot: 100,
        stacks: [150; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: round.clone(),
        river: round,
    };
    let deals = deals::exact(
        "KcTd7h4s",
        ["QhQdJh3s", "KhKs9h8d:1e-300,QcJs9s8c"],
        Default::default(),
        &cancel,
    )?
    .unwrap();
    let options = TrainOptions {
        max_iterations: 1,
        ..Default::default()
    };
    let mut x = Explorer::solve(
        Betting::new(&game, 64)?,
        deals,
        Limits::default(),
        options,
        &cancel,
        |_| {},
    )?
    .unwrap();

    // Give only the rare kings a bet. The initial uniform average has
    // positive support everywhere, so evaluate this pure choice explicitly.
    let g = Prepared::new(
        &x.layout.betting,
        &x.layout.deals,
        Limits::default(),
        &cancel,
    )?
    .unwrap();
    let ip = g.tree().root().play(0, Check)?;
    let kh = parse_card("Kh")?;
    for row in g.rows(ip.index()).unwrap() {
        let bet = x
            .layout
            .deals
            .hand(row.key.hand)
            .unwrap()
            .cards
            .contains(&kh);
        x.solution.strategy[row.cells].copy_from_slice(if bet { &[0., 1.] } else { &[1., 0.] });
    }
    x.solution.report = g.evaluate(&x.solution.strategy, &cancel)?.unwrap();
    let mut line = vec![Play(0, Check), Play(1, Bet(100)), Play(0, Call(100))];
    let deal = x.replay(&line)?;
    assert!((deal.reach / 5e-301 - 1.).abs() < 1e-12);
    let Next::Deal(cards) = deal.next else {
        panic!()
    };
    assert_eq!(cards.len(), 40);
    assert!(
        cards
            .iter()
            .all(|&(c, p)| c != kh && (p - 0.025).abs() < 1e-14)
    );
    line.push(Deal(kh));
    assert!(x.replay(&line).is_err());
    line.pop();
    line.extend([Deal(parse_card("2c")?), Play(0, Check)]);
    let Next::Act { hands, .. } = x.replay(&line)?.next else {
        panic!()
    };
    assert_eq!(hands.len(), 2);
    let air = hands.iter().find(|h| !h.combo.cards.contains(&kh)).unwrap();
    assert_eq!(air.share, 0.);
    assert!(air.metrics.action_ev.is_some());
    Ok(())
}
