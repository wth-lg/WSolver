//! Next-card marginals from already priced final boards.
use super::{Card, RunoutReport, average};

/// One card or a set of cards, conditional on the same visible line.
#[derive(Clone, Copy, Debug)]
pub struct Distribution {
    /// None if the line has zero reach, Some(0) if the cards alone do.
    pub probability: Option<f64>,
    /// Net ticks given this event. Undefined with zero event mass.
    pub net: Option<[f64; 3]>,
}

#[derive(Clone, Copy, Debug)]
pub struct CardPrice {
    pub card: Card,
    pub value: Distribution,
}

#[derive(Debug)]
pub struct CardBreakdown {
    /// Price before the next card, conditional on the turn if selected.
    pub net: Option<[f64; 3]>,
    /// Every possible next card under the original ranges and hand filter.
    pub rows: Vec<CardPrice>,
}

#[derive(Clone, Copy, Default)]
struct Sum {
    possible: bool,
    mass: f64,
    net: [f64; 3],
}
impl Sum {
    fn add(&mut self, mass: f64, net: Option<[f64; 3]>) {
        self.possible = true;
        self.mass += mass;
        if let Some(net) = net {
            for (v, x) in self.net.iter_mut().zip(net) {
                *v += mass * x;
            }
        }
    }
    fn finish(self, total: f64) -> Distribution {
        Distribution {
            probability: (total > 0.).then(|| (self.mass / total).min(1.)),
            net: average(self.net, self.mass),
        }
    }
}

impl CardBreakdown {
    /// For example, pool all four suits of a rank. Weight values by the
    /// chance of each card on this line. An impossible group returns None.
    pub fn group(&self, keep: impl Fn(Card) -> bool) -> Option<Distribution> {
        let mut sum = Sum::default();
        for r in self.rows.iter().filter(|r| keep(r.card)) {
            sum.add(r.value.probability.unwrap_or(0.), r.value.net);
        }
        sum.possible
            .then(|| sum.finish(if self.net.is_some() { 1. } else { 0. }))
    }
}

impl RunoutReport {
    /// Next cards at the end of betting. When it ended on the flop,
    /// passing a turn conditions all river values and odds on that card.
    /// Does not require the original strategy or any more evaluations.
    pub fn next_cards(&self, turn: Option<Card>) -> Result<CardBreakdown, String> {
        let flop = self.visible.cards().len() == 3;
        if let Some(c) = turn {
            if !flop {
                return Err("the turn is already on this board".into());
            }
            if c >= 52 || self.visible.cards().contains(&c) {
                return Err("select a turn outside the flop".into());
            }
        }
        let mut sums = [Sum::default(); 52];
        let mut total = Sum::default();
        for row in &self.rows {
            let board = row.board.cards();
            let (a, b) = (board[3], board[4]);
            let p = row.probability.unwrap_or(0.);
            // Betting has ended. For any deal the two orders of an
            // unordered pair have equal mass and identical payouts.
            let mut include = |card: Card, mass: f64| {
                sums[usize::from(card)].add(mass, row.net);
                total.add(mass, row.net);
            };
            match turn {
                None if flop => {
                    include(a, p * 0.5);
                    include(b, p * 0.5);
                }
                None => include(b, p),
                Some(c) if c == a => include(b, p * 0.5),
                Some(c) if c == b => include(a, p * 0.5),
                Some(_) => {}
            }
        }
        if turn.is_some() && !total.possible {
            return Err("no compatible deal can produce that turn".into());
        }
        Ok(CardBreakdown {
            net: if turn.is_none() {
                self.net
            } else {
                average(total.net, total.mass)
            },
            rows: sums
                .into_iter()
                .enumerate()
                .filter(|(_, s)| s.possible)
                .map(|(i, s)| CardPrice {
                    card: i as Card,
                    value: s.finish(total.mass),
                })
                .collect(),
        })
    }
}
