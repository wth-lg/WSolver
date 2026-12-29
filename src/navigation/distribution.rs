//! Conditional deal probabilities on the solved starting street.

mod blockers;
mod changes;
mod exchange;
pub use blockers::{BlockerComparison, BlockerGroup, GroupAction, PinnedAction};
pub use changes::{ActionChange, HandChange};
pub use exchange::{Exchange, ExchangeHand, OpeningExchange};

use super::{Choice, Decision, Solved};
use chop_solver::{
    cards::{Card, parse_card},
    equity::{COMBOS, combo_index},
    range::Combo,
    solve::NodeReport,
};

#[derive(Debug)]
pub struct Hand {
    /// Board-filtered starting hand, including its original weight.
    pub combo: Combo,
    /// Weight times this seat's earlier action frequencies, before card removal.
    /// Recomputed in f64 from reported strategies to preserve rare lines.
    pub reach: f64,
    /// Share of legal deals at this decision, including the other seat's reach.
    pub probability: f64,
}

#[derive(Debug)]
pub struct Frequency<'a> {
    /// Exact tree key, strategy column and continuation.
    pub choice: &'a Choice,
    pub probability: f64,
}

#[derive(Debug)]
pub struct Distribution<'a> {
    /// Probability of the public line given a legal deal at the street root.
    pub probability: f64,
    /// OOP then IP, in native combo order. Impossible hands have zero share.
    pub hands: [Vec<Hand>; 2],
    /// Actor frequencies given this line, in native column order.
    pub actions: Vec<Frequency<'a>>,
    /// Public line and acting seat for these probabilities.
    pub decision: &'a Decision,
    report: &'a NodeReport,
}

impl<'a> Distribution<'a> {
    /// Actor's mix if the non-acting seat holds these two cards, in either
    /// order. None if the holding cannot occur on this line.
    pub fn actions_given(&self, cards: [Card; 2]) -> Option<Vec<Frequency<'a>>> {
        Some(mix(
            self.decision,
            self.report,
            &self.hands[self.report.player],
            self.compatible(cards)?,
        ))
    }

    fn compatible(&self, [a, b]: [Card; 2]) -> Option<impl Fn(&Hand) -> f64 + use<>> {
        let actor = self.report.player;
        if a == b
            || !self.hands[1 - actor]
                .iter()
                .any(|h| h.probability > 0. && h.combo.holds(a) && h.combo.holds(b))
        {
            return None;
        }
        // Conditioning fixes the other hand. Weight by own reach alone
        // among compatible hands, or blockers would count twice.
        Some(move |h: &Hand| {
            if h.combo.holds(a) || h.combo.holds(b) {
                0.
            } else {
                h.reach
            }
        })
    }
}

fn mix<'a>(
    decision: &'a Decision,
    report: &NodeReport,
    hands: &[Hand],
    weight: impl Fn(&Hand) -> f64,
) -> Vec<Frequency<'a>> {
    let mut actions: Vec<_> = decision
        .choices
        .iter()
        .map(|choice| Frequency {
            choice,
            probability: 0.,
        })
        .collect();
    let mut total = 0.;
    for (hand, row) in hands.iter().zip(&report.combos) {
        let w = weight(hand);
        total += w;
        for (action, &p) in actions.iter_mut().zip(&row.strategy) {
            action.probability += w * f64::from(p);
        }
    }
    for action in &mut actions {
        action.probability /= total;
    }
    actions
}

// Assign each hand its joint mass. Only the identical combo is counted
// twice in the two blocked-card sums.
fn weigh(own: &mut [Hand], other: &[Hand]) -> Result<f64, String> {
    let mut total = 0.;
    let mut held = [0.; 52];
    let mut same = [0.; COMBOS];
    for h in other {
        let [a, b] = h.combo.cards;
        let w = h.reach;
        total += w;
        held[a as usize] += w;
        held[b as usize] += w;
        same[combo_index(a, b)] = w;
    }
    let mut mass = 0.;
    for h in own {
        let [a, b] = h.combo.cards;
        let mut live = total - held[a as usize] - held[b as usize] + same[combo_index(a, b)];
        // Below 1% remaining, subtraction can amplify rounding by over
        // 100x or even erase every legal hand. Sum those hands directly.
        if live < total * 0.01 && h.reach > 0. {
            live = other
                .iter()
                .filter(|g| !g.combo.overlaps(&h.combo))
                .map(|g| g.reach)
                .sum();
        }
        h.probability = h.reach * live;
        if h.reach > 0. && live > 0. && h.probability == 0. {
            return Err("legal deal weight too small for f64".into());
        }
        mass += h.probability;
    }
    Ok(mass)
}

impl Solved {
    /// Both seats' marginals and the actor's strategy on one decision.
    /// An unknown index is an error. A valid but unreachable line returns None.
    /// Native EV availability is independent of deal probability.
    pub fn distribution(&self, index: usize) -> Result<Option<Distribution<'_>>, String> {
        let node = self
            .tree
            .decisions()
            .get(index)
            .ok_or("unknown decision index")?;
        let report = &self.solution.nodes[index];
        // Each seat's first report supplies its board-filtered starting
        // range. At the root, IP has its full prior even if OOP never checks.
        let first = node.line.first().map_or("check", String::as_str);
        let mut hands = [Vec::new(), Vec::new()];
        for decision in [&self.tree.decisions()[0], self.tree.decision(&[first])?] {
            let rows = &self.solution.nodes[decision.index].combos;
            let side = &mut hands[decision.player];
            side.reserve(rows.len());
            for c in rows {
                let (a, b) = c
                    .cards
                    .split_at_checked(2)
                    .ok_or("expected two hole cards")?;
                let cards = [parse_card(a)?, parse_card(b)?];
                side.push(Hand {
                    combo: Combo {
                        cards,
                        weight: c.weight,
                    },
                    reach: f64::from(c.reach),
                    probability: 0.,
                });
            }
        }
        let [oop, ip] = &mut hands;
        let root = weigh(oop, ip)?;
        // Native cumulative reaches round to f32 after every step. Replay
        // only this public path in f64 so rare live branches survive.
        // All reports for a seat use the same native combo order.
        for (i, key) in node.line.iter().enumerate() {
            let prior = self.tree.decision(&node.line[..i])?;
            let column = prior.choice(key)?.column;
            let rows = &self.solution.nodes[prior.index].combos;
            for (hand, row) in hands[prior.player].iter_mut().zip(rows) {
                hand.reach *= f64::from(row.strategy[column]);
            }
        }
        let [oop, ip] = &mut hands;
        let mass = if index == 0 { root } else { weigh(oop, ip)? };
        if mass == 0. {
            return Ok(None);
        }
        weigh(ip, oop)?;
        for h in oop.iter_mut().chain(ip) {
            h.probability /= mass;
        }
        let actions = mix(node, report, &hands[node.player], |h| h.probability);
        Ok(Some(Distribution {
            probability: mass / root,
            hands,
            actions,
            report,
            decision: node,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::Tree;

    #[test]
    fn blockers_and_rare_reaches_survive_a_reraise() {
        let spot = crate::from_json(
            br#"{
            "board":"Qs 9h 4d 2c 6s","pot":10,"stack":100,
            "oop_range":"AsAd:1e-30,KhKc,QsQd","ip_range":"KhKd,TsTd:1e-30",
            "river":{"bet":[50,100],"raise":[50],"allin":false},"raise_cap":2,
            "target_exploitability":1,"max_iterations":2,
            "locks":[
                {"line":[],"hands":"AA","strategy":{"check":1e-30,"bet:5":1}},
                {"line":[],"hands":"KK","strategy":{"bet:5":1}},
                {"line":["check"],"strategy":{"bet:5":1}},
                {"line":["check","bet:5"],"strategy":{"raise:15":1e-30,"fold":1}},
                {"line":["check","bet:5","raise:15"],"strategy":{"raise:35":1}}
            ]
        }"#,
        )
        .unwrap();
        let solved = Tree::new(spot).unwrap().solve().unwrap();
        let at = |line: &[&str]| {
            solved
                .distribution(solved.tree().decision(line).unwrap().index)
                .unwrap()
        };
        let root = at(&[]).unwrap();
        // KK blocks the heavy IP holding. AA and KK each get half the
        // legal mass to f64 precision, even though AA is extremely rare.
        assert_eq!(root.hands[0].len(), 2);
        assert!(
            root.hands[0]
                .iter()
                .all(|h| (h.probability - 0.5).abs() < 1e-12)
        );
        let tiny = f64::from(1e-30f32);
        let check = solved.tree().decisions()[0].choice("check").unwrap().column;
        let blocked = root
            .actions_given([parse_card("Kd").unwrap(), parse_card("Kh").unwrap()])
            .unwrap();
        assert_eq!(blocked[check].probability, tiny);
        assert_eq!(root.actions[check].probability, tiny / 2.);
        let deep = at(&["check", "bet:5", "raise:15", "raise:35"]).unwrap();
        assert!((deep.probability / (tiny * tiny / 2.) - 1.).abs() < 1e-12);
        assert!(at(&["bet:10"]).is_none());
        assert!(solved.distribution(usize::MAX).is_err());
    }
}
