//! Small games can store the compatible opponents of each holding.
use super::{Hand, Values};
use crate::equity::omaha::sweep::Ranked;
use rayon::prelude::*;

struct Pair {
    index: u16,
    sign: i8,
    mass: f64,
}

pub(super) struct Direct {
    pairs: [Vec<Vec<Pair>>; 2],
    pub matchups: usize,
}

impl Direct {
    pub(super) fn new(
        hands: &mut [Vec<Hand>; 2],
        [left, right]: [Vec<Ranked>; 2],
    ) -> Result<Self, String> {
        let mut pairs = hands
            .each_ref()
            .map(|side| (0..side.len()).map(|_| Vec::new()).collect::<Vec<_>>());
        let mut total = 0.;
        let mut count = 0;
        for (i, a) in left.iter().enumerate() {
            for (j, b) in right.iter().enumerate() {
                if a.held & b.held != 0 {
                    continue;
                }
                let mass = a.hand.weight * b.hand.weight;
                if !mass.is_normal() {
                    return Err("combined hand weight too small".into());
                }
                let sign = a.rank.cmp(&b.rank) as i8;
                pairs[0][i].push(Pair {
                    index: j as u16,
                    sign,
                    mass,
                });
                pairs[1][j].push(Pair {
                    index: i as u16,
                    sign: -sign,
                    mass,
                });
                total += mass;
                count += 1;
            }
        }
        if count == 0 {
            return Err("no legal pair of hands on this board".into());
        }
        // Condition on the acting hand before multiplying by action probabilities.
        // Its prior cancels in regret matching and conditional action EVs. Applying
        // it inside those calculations can underflow for rare hands.
        for (hand, list) in hands.iter_mut().flatten().zip(pairs.iter_mut().flatten()) {
            let mass: f64 = list.iter().map(|pair| pair.mass).sum();
            hand.prior = mass / total;
            for pair in list {
                pair.mass /= mass;
            }
        }
        Ok(Self {
            pairs,
            matchups: count,
        })
    }

    pub(super) fn evaluate(
        &self,
        seat: usize,
        hands: &[Vec<Hand>; 2],
        bets: &[f64],
        average: bool,
        out: &mut [Values],
    ) {
        let opponents = &hands[1 - seat];
        let oop = seat == 0;
        let eval = |(index, v): (usize, &mut Values)| {
            *v = Values::default();
            for pair in &self.pairs[seat][index] {
                let other = &opponents[pair.index as usize];
                let action = other.open.policy(average);
                let sign = f64::from(pair.sign);
                let showdown = 0.5 * (1. + sign);
                let checked = pair.mass * action[0];
                let can_bet = if oop { pair.mass } else { checked };
                v.open_mass += can_bet;
                v.open[0] += checked * showdown;
                for (i, &bet) in bets.iter().enumerate() {
                    let called = showdown + sign * bet;
                    let [fold, call] = other.reply[i].policy(average);
                    v.open[i + 1] += can_bet * (fold + call * called);
                    let facing = pair.mass * action[i + 1];
                    v.reply_mass[i] += facing;
                    v.call[i] += facing * called;
                }
            }
            hands[seat][index].finish(v, bets.len(), oop, average);
        };
        if self.matchups >= 4096 && rayon::current_num_threads() > 1 {
            out.par_iter_mut().enumerate().for_each(eval);
        } else {
            out.iter_mut().enumerate().for_each(eval);
        }
    }
}
