//! Exact river calls against one frozen chip policy. Only aggregate opposing
//! outcomes leave the explorer. The two selected hands are alternatives.

use super::{
    Action, AtomicBool, Card, Explorer, Position, Step,
    deals::Seat,
    replay::{Sum, share},
};
use crate::{
    equity::omaha::{Selection, best_five},
    pot_limit::Kind,
};
use std::{cmp::Ordering, sync::atomic::Ordering::Relaxed};

/// Common price in whole ticks. The enclosing position describes the line
/// before calling. Each hand uses its own conditional opponent distribution.
#[derive(Debug)]
pub struct RiverComparison {
    /// Acting seat, OOP (0) or IP (1).
    pub seat: usize,
    /// Extra ticks to call now, capped by the caller's remaining stack.
    pub call: u32,
    /// Each player's matched commitment from spot start after calling.
    pub matched: u32,
    /// Uncalled ticks returned to the bettor.
    pub refund: u32,
    /// Pot after calling and returning the excess.
    pub contested: u32,
    /// Break-even fraction of the actual pot payout, call / contested.
    pub required_pot_share: f64,
    /// Caller payout on a split. OOP takes any odd tick.
    pub tie_award: u32,
    /// Legal private pairs on this physical board, before action weights.
    pub worlds: usize,
    /// Same order as requested.
    pub hands: [RiverHand; 2],
}

#[derive(Debug)]
pub struct RiverHand {
    pub cards: [Card; 4],
    pub best: Selection,
    /// Probability among all acting hands on this line, before acting now.
    pub share: f64,
    /// Number of compatible opposing holdings with positive line mass.
    pub opponents: usize,
    /// Actor's win, tie and loss probabilities given this hand and line.
    pub win: f64,
    pub tie: f64,
    pub loss: f64,
    /// Wins plus half the ties. For odd pots use the actual tie award for EV.
    pub showdown_share: f64,
    /// Frozen policy frequencies for this exact hand. Raises may also be legal.
    pub fold_frequency: f64,
    pub call_frequency: f64,
    /// Profile net ticks from spot start, including refunds.
    pub fold_ev: f64,
    pub call_ev: f64,
    /// Incremental value of calling instead of folding now.
    pub call_minus_fold: f64,
}

#[derive(Default)]
struct Outcomes {
    mass: Sum,
    win: Sum,
    tie: Sum,
    loss: Sum,
    opponents: usize,
}

impl Explorer {
    /// Compare two distinct, positively reached holdings in any card order.
    /// Rebuild the comparison when the game, public steps or seat change.
    /// Visits the matching board once, with constant scratch. Rejects more
    /// than `max_worlds` pairs or 4096 (64 hands per seat in the editor).
    /// Cancellation before or after that bounded visit returns Ok(None).
    pub fn compare_river(
        &self,
        steps: &[Step],
        seat: usize,
        cards: [[Card; 4]; 2],
        max_worlds: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Position<'_, RiverComparison>>, &'static str> {
        if cancel.load(Relaxed) {
            return Ok(None);
        }
        let view = self.chip_view();
        let line = view.follow(steps)?;
        let node = line.node;
        if line.board.len() != 5 || node.kind() != Kind::Decision(seat) {
            return Err("Choose the acting seat at a river decision.");
        }
        let mut choices = node.choices();
        let (Some((Action::Fold, _)), Some((Action::Call(call), end))) =
            (choices.next(), choices.next())
        else {
            return Err("Choose a river decision facing a bet or raise.");
        };
        let worlds = line.worlds.len();
        if worlds > max_worlds.min(4096) {
            return Err("Too many compatible pairs on this river for the comparison budget.");
        }

        let actor = [Seat::Oop, Seat::Ip][seat];
        let plan = &self.layout.deals;
        let find = |hand| {
            plan.lookup(actor, hand, line.board)
                .ok_or("Choose an available holding for this seat and board.")
        };
        let groups = [find(cards[0])?, find(cards[1])?];
        if groups[0].key == groups[1].key {
            return Err("Choose two different holdings.");
        }

        // The same joint mass as replay, before the current choice. Keep each
        // hand’s denominator separate, including both prior action sequences.
        let mut outcomes = [Outcomes::default(), Outcomes::default()];
        let total = view.visit(&line, |i, mass| {
            if mass == 0. {
                return;
            }
            let world = &plan.worlds()[i];
            let Some(k) = groups.iter().position(|g| g.key.hand == world.hand(actor)) else {
                return;
            };
            let bins = &mut outcomes[k];
            bins.opponents += 1;
            bins.mass.add(mass);
            let order = if seat == 0 {
                world.order
            } else {
                world.order.reverse()
            };
            match order {
                Ordering::Greater => bins.win.add(mass),
                Ordering::Equal => bins.tie.add(mass),
                Ordering::Less => bins.loss.add(mass),
            }
        })?;
        if cancel.load(Relaxed) {
            return Ok(None);
        }

        // All worlds in a group share the actor’s row on this exact board.
        let branch = self.layout.nodes[node.index()].unwrap();
        let hand = |k: usize| {
            let bins = &outcomes[k];
            let mass = bins.mass.total();
            if mass == 0. {
                return Err("Both holdings must reach this river line.");
            }
            let win = share(bins.win.total(), mass)?;
            let tie = share(bins.tie.total(), mass)?;
            let loss = share(bins.loss.total(), mass)?;
            let cards = plan.hand(groups[k].key.hand).unwrap().cards;
            let best = best_five(line.board, cards).map_err(|_| "Invalid river holding.")?;
            let (row, policy) = view.row(branch, groups[k].worlds[0] as usize);
            let ev = self
                .solution
                .report
                .row(row)
                .unwrap()
                .action_ev
                .ok_or("Missing river action prices.")?;
            Ok(RiverHand {
                cards,
                best,
                share: share(mass, total)?,
                opponents: bins.opponents,
                win,
                tie,
                loss,
                showdown_share: share(bins.win.total() + 0.5 * bins.tie.total(), mass)?,
                fold_frequency: policy[0],
                call_frequency: policy[1],
                fold_ev: ev[0],
                call_ev: ev[1],
                call_minus_fold: ev[1] - ev[0],
            })
        };
        let [a, b] = end.committed();
        let matched = a.min(b);
        let refund = a.abs_diff(b);
        let contested = end.pot() - refund;
        let next = RiverComparison {
            seat,
            call,
            matched,
            refund,
            contested,
            required_pot_share: f64::from(call) / f64::from(contested),
            tie_award: (end.net(Ordering::Equal)?[seat] + i64::from(matched)) as u32,
            worlds,
            hands: [hand(0)?, hand(1)?],
        };
        line.position(next, total).map(Some)
    }
}
