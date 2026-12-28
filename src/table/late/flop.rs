//! Exact ranges in a trained late-position game. Condition on one live
//! player's two cards, a specific flop and the actions up to a public node.
//! A preflop decision never gets to see that flop. A player's own earlier
//! moves have constant likelihood across the two hidden hands, so we keep
//! that factor separate from the normalization of the joint distribution.

mod price;
use super::{Card, Observation, Profile, Runouts, Street, plan::Branch};
use crate::table::streets::Node;
pub use price::{Move, Price, Value};

#[derive(Clone, Copy)]
struct Holding {
    key: Observation,
    weight: f64,
    fallback: bool,
}

/// Each pair index refers to [Runouts::pairs] in the supplied table. The
/// opponents are in seat order, even when one has already chosen to fold.
pub struct Line<'a> {
    profile: &'a Profile,
    cards: &'a Runouts,
    node: Node<'a>,
    seat: usize,
    others: [usize; 2],
    own: Holding,
    fields: [Vec<Holding>; 2],
    marginal: [Vec<f64>; 2],
    total: f64,
    fallback: f64,
}

impl Profile {
    /// Use the same player and cards as play passes to another seat.
    /// The fixed seat must still be live. Terminals on the flop are allowed.
    pub fn flop_line<'a>(
        &'a self,
        node: usize,
        seat: usize,
        cards: &'a Runouts,
    ) -> Result<Line<'a>, &'static str> {
        let current = self
            .tree()
            .node(node)
            .filter(|n| n.street() == Street::Flop)
            .ok_or("Choose a flop node.")?;
        if !(3..6).contains(&seat) || current.live_mask() & (1 << seat) == 0 {
            return Err("Choose a player still in this pot.");
        }
        let mut path = Vec::new();
        let mut child = node;
        for &b in self.plan.branches.iter().rev() {
            if (b.first..b.first + b.len).contains(&child) {
                path.push((b, child - b.first));
                child = b.node;
            }
        }
        debug_assert_eq!(child, 0);
        path.reverse();
        let others = match seat {
            3 => [4, 5],
            4 => [3, 5],
            _ => [3, 4],
        };
        let entry = |s, h| self.holding(&path, s, h, cards.flop());
        let own = entry(seat, cards.hand());
        let fields: [Vec<_>; 2] =
            others.map(|s| cards.pairs().iter().map(|&h| entry(s, h)).collect());
        let pairs = cards.pairs();
        let mut marginal = [vec![0.; pairs.len()], vec![0.; pairs.len()]];
        let mut total = 0.;
        let mut fallback = 0.;
        for (i, a) in fields[0].iter().enumerate() {
            for (j, b) in fields[1].iter().enumerate() {
                if overlaps(pairs[i], pairs[j]) {
                    continue;
                }
                let w = a.weight * b.weight;
                marginal[0][i] += w;
                marginal[1][j] += w;
                total += w;
                if own.fallback || a.fallback || b.fallback {
                    fallback += w;
                }
            }
        }
        if total <= 0. || !total.is_finite() {
            return Err("The other players never take this line with those cards.");
        }
        for p in marginal.iter_mut().flatten() {
            *p /= total;
        }
        Ok(Line {
            profile: self,
            cards,
            node: current,
            seat,
            others,
            own,
            fields,
            marginal,
            total,
            fallback: fallback / total,
        })
    }

    fn holding(
        &self,
        path: &[(Branch, usize)],
        seat: usize,
        hand: [Card; 2],
        flop: [Card; 3],
    ) -> Holding {
        let key = Observation::known(hand, Some(flop));
        let mut weight = 1.;
        let mut fallback = false;
        for &(branch, action) in path {
            if branch.actor + 3 != seat {
                continue;
            }
            let visible = if branch.flop {
                key
            } else {
                Observation { flop: None, ..key }
            };
            let row = &self.rows[branch.index(visible).unwrap()];
            weight *= row.strategy()[action];
            fallback |= row.coverage.counterfactual == 0;
        }
        Holding {
            key,
            weight,
            fallback,
        }
    }
}

fn overlaps(a: [Card; 2], [x, y]: [Card; 2]) -> bool {
    a.contains(&x) || a.contains(&y)
}

impl<'a> Line<'a> {
    pub fn node(&self) -> Node<'a> {
        self.node
    }
    pub fn cards(&self) -> &'a Runouts {
        self.cards
    }
    pub fn seat(&self) -> usize {
        self.seat
    }
    pub fn opponents(&self) -> [usize; 2] {
        self.others
    }
    pub fn observation(&self) -> Observation {
        self.own.key
    }
    /// Training interval for the frozen profile used throughout this line.
    pub fn training(&self) -> std::ops::Range<u64> {
        self.profile.proposals()
    }

    /// Probability of the player's own earlier actions for this fixed hand.
    pub fn own_reach(&self) -> f64 {
        self.own.weight
    }

    /// Probability of the other players' earlier actions given the fixed
    /// cards and forcing this player's actions. Multiply by [Self::own_reach]
    /// for the line probability given these cards under the full profile.
    pub fn other_reach(&self) -> f64 {
        self.total / (1081. * 990.)
    }

    /// Conditional mass that used a row without counterfactual training
    /// support on the way here. Excludes this decision and later ones.
    pub fn prefix_fallback(&self) -> f64 {
        self.fallback
    }

    /// By physical hand for one opponent. Do not multiply two marginals to
    /// recover [Self::joint]. Even non-overlapping hands can be dependent.
    pub fn marginal(&self, seat: usize) -> Option<&[f64]> {
        let i = self.others.iter().position(|&s| s == seat)?;
        Some(&self.marginal[i])
    }

    /// Probability of this ordered pair of opposing hands given the line.
    /// Conflicting cards have probability zero. Unknown indices return None.
    pub fn joint(&self, first: usize, second: usize) -> Option<f64> {
        let p = self.cards.pairs();
        if overlaps(*p.get(first)?, *p.get(second)?) {
            return Some(0.);
        }
        Some(self.fields[0][first].weight * self.fields[1][second].weight / self.total)
    }
}
