//! Price river actions under the reported Native profile. The full street is
//! available here, including actions off the played line. Earlier streets
//! lack the continuation policies after a deal.

use super::{Next, Solution, Tree, parse_board};
use crate::equity::river::{Mass, Plan};

pub(super) fn river_values(tree: &Tree, solution: &mut Solution) -> Result<(), String> {
    let spot = tree.spot();
    let board = parse_board(&spot.board)?;
    if board.len() != 5 {
        return Ok(());
    }
    let plan = Plan::from_board(&board, [&spot.oop_range, &spot.ip_range])?;
    for hero in 0..2 {
        let reach: Vec<_> = plan.combos()[1 - hero]
            .iter()
            .map(|h| f64::from(h.weight))
            .collect();
        let mut values = vec![0.; plan.combos()[hero].len()];
        Profile {
            tree,
            plan: &plan,
            hero,
        }
        .visit(solution, 0, [0.; 2], &reach, &mut values)?;
    }
    Ok(())
}

struct Profile<'a> {
    tree: &'a Tree,
    plan: &'a Plan,
    hero: usize,
}

impl Profile<'_> {
    // Carry only opponent reach down. Back up unnormalized payoffs, mixing
    // our own actions on return so even a never-played action gets a value.
    // One live path (check, bet, <=8 raises, response), at most 1081 rows
    // per seat and 40 bytes per row per level, after training has returned.
    fn visit(
        &self,
        solution: &mut Solution,
        index: usize,
        mut paid: [f64; 2],
        reach: &[f64],
        values: &mut [f64],
    ) -> Result<(), String> {
        let node = &self.tree.decisions()[index];
        let pot = f64::from(self.tree.spot().pot);
        let mine = node.player == self.hero;
        let mut masses = vec![Mass::default(); values.len()];
        let mut child = vec![0.; values.len()];
        let mut scaled = vec![0.; if mine { 0 } else { reach.len() }];
        if mine {
            self.plan.profile_masses(self.hero, reach, &mut masses);
        }
        values.fill(0.);
        for choice in &node.choices {
            let k = choice.column;
            let branch = if mine {
                reach
            } else {
                for ((dst, &w), hand) in scaled
                    .iter_mut()
                    .zip(reach)
                    .zip(&solution.nodes[index].combos)
                {
                    *dst = w * f64::from(hand.strategy[k]);
                    if !dst.is_finite() || *dst < 0. {
                        return Err("invalid native river reach".into());
                    }
                }
                &scaled
            };
            paid[node.player] = f64::from(choice.action.amount);
            if let Next::Decision(next) = choice.next {
                self.visit(solution, next, paid, branch, &mut child)?;
                if !mine {
                    for (value, &v) in values.iter_mut().zip(&child) {
                        *value += v;
                    }
                    continue;
                }
            } else if !mine {
                self.plan.profile_masses(self.hero, branch, &mut masses);
            }

            // Fold retains the folder's investment. Even a matched all-in
            // and call can differ by an f32 rounding step.
            let own = paid[self.hero];
            let other = paid[1 - self.hero];
            let tie = (pot + (other - own)) / 2.;
            for (i, m) in masses.iter().enumerate() {
                let live = m.win + m.tie + m.loss;
                // Only condition at the reporting seat. An opponent branch
                // already carries its probability in the scaled reach.
                if mine && live == 0. {
                    solution.nodes[index].combos[i].ev[k] = None;
                    continue;
                }
                let divisor = if mine { live } else { 1. };
                let value = match choice.next {
                    Next::Decision(_) => child[i] / divisor,
                    Next::Fold if mine => -own,
                    Next::Fold => live * (pot + other),
                    Next::Showdown => {
                        m.win / divisor * (pot + other) + m.tie / divisor * tie
                            - m.loss / divisor * own
                    }
                    Next::Deal { .. } => return Err("unexpected deal on river".into()),
                };
                if mine {
                    let hand = &mut solution.nodes[index].combos[i];
                    hand.ev[k] = Some(value as f32);
                    values[i] += live * value * f64::from(hand.strategy[k]);
                } else {
                    values[i] += value;
                }
            }
        }
        Ok(())
    }
}
