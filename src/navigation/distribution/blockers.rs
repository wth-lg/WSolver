use super::{Choice, Decision, Solved};
use crate::equity::features::{Category, describe};
use chop_solver::{
    cards::{Card, parse_board, parse_card},
    range::{Combo, parse_range},
};
use std::collections::BTreeMap;

/// Actor totals conditional on one exact hand of the waiting player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinnedAction {
    /// Waiting cards in native combo order.
    pub cards: [Card; 2],
    /// Compatible acting hands with positive own reach.
    pub combos: usize,
    pub reach: f64,
    /// Sum of own reach times the selected action probability.
    pub action_mass: f64,
    /// Action mass divided by compatible reach.
    pub rate: f64,
}

/// One made-hand category under one pin. All proportions are fractions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupAction {
    pub combos: usize,
    pub reach: f64,
    pub action_mass: f64,
    /// Group reach divided by total compatible reach.
    pub share: f64,
    /// Action frequency within the group. None only for an empty group.
    pub rate: Option<f64>,
    /// Group action mass divided by total compatible reach.
    pub contribution: f64,
}

#[derive(Debug, PartialEq)]
pub struct BlockerGroup {
    pub category: Category,
    /// Same pin order as [BlockerComparison::totals].
    pub sides: [GroupAction; 2],
    /// Second contribution minus first, in percentage points.
    pub delta_pp: f64,
}

#[derive(Debug)]
pub struct BlockerComparison<'a> {
    pub decision: &'a Decision,
    pub choice: &'a Choice,
    /// In request order, even when both pins name the same hand.
    pub totals: [PinnedAction; 2],
    /// Second rate minus first, in percentage points.
    pub delta_pp: f64,
    /// Weakest to strongest, including every category present on either side.
    pub groups: Vec<BlockerGroup>,
}

#[derive(Clone, Copy, Default)]
struct Mass {
    combos: usize,
    reach: f64,
    action: f64,
}

impl Mass {
    fn add(&mut self, reach: f64, action: f64) {
        self.combos += 1;
        self.reach += reach;
        self.action += action;
    }

    fn group(self, total: f64) -> GroupAction {
        GroupAction {
            combos: self.combos,
            reach: self.reach,
            action_mass: self.action,
            share: self.reach / total,
            rate: (self.reach > 0.).then(|| self.action / self.reach),
            contribution: self.action / total,
        }
    }
}

impl Solved {
    /// Compare one exact [Decision::choice] key given two alternative holdings
    /// of the non-acting seat. Card order within each holding is immaterial.
    /// The policy stays fixed. Only card removal and normalization change.
    /// No action EVs are needed. Returns an error if either pin cannot occur.
    pub fn compare_blockers(
        &self,
        index: usize,
        key: &str,
        pins: [[Card; 2]; 2],
    ) -> Result<BlockerComparison<'_>, String> {
        let decision = self
            .tree
            .decisions()
            .get(index)
            .ok_or("unknown decision index")?;
        let choice = decision.choice(key)?;
        let spot = self.tree.spot();
        let board = parse_board(&spot.board)?;
        for [a, b] in pins {
            if a >= 52 || b >= 52 || a == b {
                return Err("choose two distinct cards from the deck for each holding".into());
            }
            if board.contains(&a) || board.contains(&b) {
                return Err("the waiting hand contains a board card".into());
            }
        }

        self.tree.check_actions(&self.solution)?;
        let ranges = [
            parse_range(&spot.oop_range, &board)?,
            parse_range(&spot.ip_range, &board)?,
        ];
        let reach = self.blocker_reach(decision, &ranges)?;
        let actor = decision.player;
        let waiting = 1 - actor;
        let pin = |[a, b]: [Card; 2]| {
            let i = ranges[waiting]
                .iter()
                .position(|h| h.holds(a) && h.holds(b))
                .ok_or("hand outside the waiting player's range")?;
            if reach[waiting][i] == 0. {
                return Err("waiting hand never reaches this decision");
            }
            Ok(ranges[waiting][i].cards)
        };
        let cards = [pin(pins[0])?, pin(pins[1])?];

        // Fixing the waiting hand cancels its own reach. Accumulate each
        // compatible row directly so a tiny survivor never needs subtraction.
        let mut totals = [Mass::default(); 2];
        let mut groups = BTreeMap::<Category, [Mass; 2]>::new();
        let rows = &self.solution.nodes[index].combos;
        for ((hand, &w), row) in ranges[actor].iter().zip(&reach[actor]).zip(rows) {
            let live = cards.map(|[a, b]| !hand.holds(a) && !hand.holds(b));
            if w == 0. || !live.contains(&true) {
                continue;
            }
            let category = describe(&board, hand.cards)?.category;
            let group = groups.entry(category).or_default();
            let action = w * f64::from(row.strategy[choice.column]);
            for i in 0..2 {
                if live[i] {
                    totals[i].add(w, action);
                    group[i].add(w, action);
                }
            }
        }
        if totals.iter().any(|m| m.reach == 0.) {
            return Err(
                "no compatible acting hand reaches this decision for a selected hand".into(),
            );
        }
        let totals: [_; 2] = std::array::from_fn(|i| PinnedAction {
            cards: cards[i],
            combos: totals[i].combos,
            reach: totals[i].reach,
            action_mass: totals[i].action,
            rate: totals[i].action / totals[i].reach,
        });
        let groups = groups
            .into_iter()
            .map(|(category, mass)| {
                let sides = [
                    mass[0].group(totals[0].reach),
                    mass[1].group(totals[1].reach),
                ];
                BlockerGroup {
                    category,
                    delta_pp: 100. * (sides[1].contribution - sides[0].contribution),
                    sides,
                }
            })
            .collect();
        Ok(BlockerComparison {
            decision,
            choice,
            delta_pp: 100. * (totals[1].rate - totals[0].rate),
            totals,
            groups,
        })
    }

    // Replay only the requested line. Saved f32 reaches can round to zero.
    fn blocker_reach(
        &self,
        node: &Decision,
        ranges: &[Vec<Combo>; 2],
    ) -> Result<[Vec<f64>; 2], String> {
        let mut reach = ranges.each_ref().map(|hands| {
            hands
                .iter()
                .map(|h| f64::from(h.weight))
                .collect::<Vec<_>>()
        });
        for i in 0..=node.line.len() {
            let d = self.tree.decision(&node.line[..i])?;
            let column = node
                .line
                .get(i)
                .map(|k| d.choice(k).map(|c| c.column))
                .transpose()?;
            let rows = &self.solution.nodes[d.index].combos;
            let hands = &ranges[d.player];
            let width = d.choices.len();
            if rows.len() != hands.len() {
                return Err("missing hands in the decision report".into());
            }
            for ((row, hand), w) in rows.iter().zip(hands).zip(&mut reach[d.player]) {
                let (a, b) = row.cards.split_at_checked(2).ok_or("invalid holding")?;
                if [parse_card(a)?, parse_card(b)?] != hand.cards
                    || row.weight != hand.weight
                    || row.strategy.len() != width
                    || row.strategy.iter().any(|p| !(0.0..=1.).contains(p))
                    || (row.strategy.iter().sum::<f32>() - 1.).abs()
                        > 2. * width as f32 * f32::EPSILON
                {
                    return Err(format!("invalid hand or policy at decision {}", d.index));
                }
                if let Some(k) = column {
                    *w *= f64::from(row.strategy[k]);
                }
            }
        }
        Ok(reach)
    }
}
