//! Net chip values at a public terminal. Inside each pot the hero's
//! payout depends on the second free hand only through win, tie or
//! loss against it. The other ranks and the odd-chip order are fixed.
//! Evaluate those three outcomes only when a fixed hand changes order.

use super::{Ranks, ranks::validate};
use crate::table::{MAX_SEATS, deals::rank_on_board, streets::Node};
use chop_solver::equity::COMBOS;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Value {
    /// Total weight of legal opposing hands within this draw.
    pub mass: f64,
    /// Sum of weight times net ticks from the start of the hand.
    pub net: f64,
}

impl Value {
    /// No price when every opponent is blocked.
    pub fn mean(&self) -> Option<f64> {
        (self.mass > 0.).then(|| self.net / self.mass)
    }
}

impl Ranks<'_> {
    /// Settle a given terminal for either player in the free pair.
    /// Supply the other player's weight, including their earlier
    /// actions. Multiply both fields by the same draw correction
    /// before combining results across draws.
    pub fn payoff(
        &self,
        end: Node<'_>,
        seat: usize,
        other: &[f64],
    ) -> Result<Vec<Value>, &'static str> {
        if end.actor().is_some() || end.committed().len() != self.draw().seats {
            return Err("Choose a finished line with the same number of seats.");
        }
        if !self.draw().pair.contains(&seat) {
            return Err("Choose one of the two unassigned players.");
        }
        validate(other)?;
        let mut out = vec![Value::default(); COMBOS];
        self.terminal(end, seat, other, |i, v| out[i] = v);
        Ok(out)
    }

    pub(super) fn terminal(
        &self,
        end: Node<'_>,
        seat: usize,
        other: &[f64],
        mut write: impl FnMut(usize, Value),
    ) {
        let draw = self.draw();
        let [a, b] = draw.pair;
        let opp = if a == seat { b } else { a };
        let live = end.live_mask();
        let showdown = live.count_ones() > 1 && live & (1 << seat) != 0;
        let compare = showdown && live & (1 << opp) != 0;
        let mut ranks = [0; MAX_SEATS];
        if showdown {
            let rank = rank_on_board(&draw.cards);
            for (i, r) in ranks.iter_mut().enumerate().take(draw.seats) {
                if live & (1 << i) != 0
                    && let Some(cards) = draw.hand(i)
                {
                    *r = rank(cards);
                }
            }
        }
        let mut next = 0;
        let mut base = 0.;
        let mut win = 0.;
        let mut tie = 0.;
        self.sweep(other, compare, |i, r, m| {
            if r >= next {
                next = u32::MAX;
                for (j, &s) in ranks[..draw.seats].iter().enumerate() {
                    if j == seat || j == opp || s == 0 {
                        continue;
                    }
                    if s >= r {
                        next = next.min(if s == r { s + 1 } else { s });
                    }
                }
                ranks[seat] = r;
                let mut net = |vs| {
                    ranks[opp] = vs;
                    end.settle(&ranks[..draw.seats])
                        .expect("validated terminal")
                        .net[seat] as f64
                };
                base = net(u32::MAX);
                if compare {
                    win = net(0) - base;
                    tie = net(r) - base;
                }
            }
            write(
                i,
                Value {
                    mass: m.total,
                    net: base * m.total + win * m.weaker + tie * m.tied,
                },
            );
        });
    }
}
