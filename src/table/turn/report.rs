//! Condition the first river decision on each possible card.
use super::{AtomicBool, Card, Decision, Ordering, Pair, Solution, ThreadPool};
use crate::table::Action;
use rayon::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Breakdown {
    /// Joint mass of the line and any card and hand specified by the row.
    /// Divide a row by the matching total for conditional card probability.
    pub reach: f64,
    /// Whole-hand net in big blinds, averaged under both players' policies.
    pub net_bb: f64,
    pub mix: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RiverRow {
    pub card: Card,
    /// None if no compatible hands played this line.
    pub range: Option<Breakdown>,
    /// None if no hand was requested, or it cannot reach this card.
    pub hand: Option<Breakdown>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RiverReport {
    pub node: usize,
    pub seat: usize,
    pub combo: Option<u16>,
    pub actions: Vec<Action>,
    pub cards: Vec<RiverRow>,
    pub range: Breakdown,
    pub hand: Option<Breakdown>,
}

impl Breakdown {
    fn new(n: usize) -> Self {
        Self {
            reach: 0.,
            net_bb: 0.,
            mix: vec![0.; n],
        }
    }
    fn add(&mut self, h: &Pair) {
        self.reach += h.reach;
        for (m, o) in self.mix.iter_mut().zip(&h.offers) {
            let w = h.reach * o.frequency;
            *m += w;
            self.net_bb += w * o.played;
        }
    }
    fn finish(mut self) -> Option<Self> {
        if self.reach <= 0. {
            return None;
        }
        self.net_bb /= self.reach;
        self.mix.iter_mut().for_each(|v| *v /= self.reach);
        Some(self)
    }
    pub(super) fn combine<'a>(n: usize, items: impl Iterator<Item = &'a Self>) -> Option<Self> {
        let mut all = Self::new(n);
        for x in items {
            all.reach += x.reach;
            all.net_bb += x.reach * x.net_bb;
            for (v, m) in all.mix.iter_mut().zip(&x.mix) {
                *v += x.reach * m
            }
        }
        all.finish()
    }
}

impl Solution {
    /// All rivers after a turn line. No later river action may be fixed yet.
    /// The caller's pool parallelizes cards. Totals reduce in card order.
    pub fn river_report(
        &self,
        node: usize,
        combo: Option<u16>,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<RiverReport>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let p = self.plan();
        let Some(row) = p
            .rows
            .get(node)
            .and_then(Option::as_ref)
            .filter(|r| r.river())
        else {
            return Err("Choose a river decision.");
        };
        if !p
            .rows
            .iter()
            .flatten()
            .any(|r| !r.river() && r.children.contains(&node))
        {
            return Err("Compare rivers before the first river move.");
        }
        let chance = p.cards.chance();
        let side = row.side;
        if let Some(h) = combo
            && !chance.hands()[side].iter().any(|x| x.combo == h)
        {
            return Err("Choose a hand in the acting player’s turn range.");
        }
        let actions: Vec<_> = p
            .tree
            .node(node)
            .unwrap()
            .choices()
            .map(|(a, _)| a)
            .collect();
        let n = actions.len();
        let summarize = |d: Decision| RiverRow::summarize(d, n, combo, p.chips, side);
        let deck: Vec<_> = p.cards.cards().collect();
        let results: Vec<_> = pool.install(|| {
            deck.par_iter()
                .map(|&c| {
                    self.inspect(node, Some(c), pool, stop)
                        .map(|d| d.map(summarize))
                })
                .collect()
        });
        let mut cards = Vec::with_capacity(deck.len());
        for result in results {
            let Some(row) = result? else { return Ok(None) };
            cards.push(row);
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let range = Breakdown::combine(n, cards.iter().filter_map(|c| c.range.as_ref()))
            .ok_or("No hands reach the river on this line.")?;
        let hand = Breakdown::combine(n, cards.iter().filter_map(|c| c.hand.as_ref()));
        Ok(Some(RiverReport {
            node,
            seat: chance.seats()[side],
            actions,
            cards,
            combo,
            range,
            hand,
        }))
    }
}

impl RiverRow {
    pub(super) fn summarize(
        d: Decision,
        n: usize,
        combo: Option<u16>,
        chips: super::Chips,
        side: usize,
    ) -> Self {
        let mut range = Breakdown::new(n);
        let mut hand = Breakdown::new(n);
        for h in &d.hands {
            range.add(h);
            if Some(h.combo) == combo {
                hand.add(h)
            }
        }
        let net = |mut v: Breakdown| {
            v.net_bb = (v.net_bb - f64::from(chips.paid[side])) / f64::from(chips.blind);
            v
        };
        RiverRow {
            card: d.card.unwrap(),
            range: range.finish().map(net),
            hand: hand.finish().map(net),
        }
    }
}
