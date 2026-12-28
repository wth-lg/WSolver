//! Condition the chart's complete average on the public line, then quote
//! a separate Study tree. No postflop prices feed back into the chart.
use super::super::solve::Book;
use crate::desktop::model::{Compact, Limits, Setup, chips, menus::Menus};
use chop_solver::{
    cards::{Card, card_name},
    tree::Kind,
};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    postflop::{CompactEstimate, Preflight},
    table::{Action, heads_up::Prepared},
};

pub(super) struct Preview {
    pub setup: Setup,
    pub hands: [usize; 2],
    pub pairs: usize,
    pub prior: f64,
    pub given: f64,
    pub opening: String,
    pub estimate: CompactEstimate,
}

impl Preview {
    pub fn prepare(
        book: &Book,
        line: &[(Action, usize)],
        board: [Card; 3],
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let mut node = book.tree.root();
        let mut actions = Vec::with_capacity(line.len());
        for &(action, index) in line {
            actions.push((node.actor().ok_or("The preflop line has ended.")?, action));
            node = book.tree.node(index).ok_or("Unknown preflop action.")?;
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .map_err(|_| "Could not start the flop worker.")?;
        let mut prepared = Prepared::new(&book.tree, &pool, stop)?.ok_or("Cancelled")?;
        let policy = prepared.policy(|n| &book.rows[n.index()])?;
        let flop = prepared
            .flop(&policy, &actions, board, stop)?
            .ok_or("Cancelled")?;
        if flop.node != node.index() {
            return Err("The chart line changed.".into());
        }
        let mut menus = Menus::new(0, "50");
        menus.cap = 0;
        for seat in menus.streets[1..].iter_mut().flatten().flatten() {
            seat.bets.clear();
        }
        let setup = Setup {
            board: board.map(card_name).join(" "),
            pot: chips(flop.pot_bb()),
            stack: chips(flop.stack_bb()),
            oop: flop.oop.text(),
            ip: flop.ip.text(),
            bets: "50".into(),
            menus: Some(Box::new(menus)),
            threads: "1".into(),
            target: "0.1".into(),
            limits: Limits {
                compact: Some(Compact::Stock),
                max_iterations: 500,
                max_memory_mb: 128,
                max_seconds: 10,
                isomorphism: false,
                ..Default::default()
            },
            line: Vec::new(),
        };
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let tree = setup.study_tree()?;
        let bet = &tree.decisions()[0].choices[1].action;
        let opening = if bet.kind == Kind::AllIn {
            format!("All-in for {} bb (stack limit)", chips(bet.amount))
        } else {
            format!("Half pot · {} bb", chips(bet.amount))
        };
        let estimate = Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)?
            .estimate(Compact::Stock.schedule())?;
        Ok(Self {
            setup,
            hands: [flop.oop.combos.len(), flop.ip.combos.len()],
            pairs: flop.positive_pairs,
            prior: flop.preflop_probability,
            given: flop.probability,
            opening,
            estimate,
        })
    }
}
