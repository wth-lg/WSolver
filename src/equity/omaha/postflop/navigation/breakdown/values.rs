//! Local move changes at one decision. Later actions and all opponent
//! strategies stay fixed. Each value uses the same units as the input.
use super::{Breakdown, Group, Row, Sum};

#[derive(Debug)]
pub struct MoveValue {
    /// Expected value if every selected hand takes this action.
    pub always: f64,
    /// Expected value given that the current strategy takes this action.
    /// None when none of the selected hands ever make this move.
    pub played: Option<f64>,
    /// Change from profile play when always taking this action in the group.
    pub change: f64,
}

#[derive(Debug)]
pub struct GroupValue {
    pub current: f64,
    pub actions: Vec<MoveValue>,
}

#[derive(Default, Clone, Copy)]
struct Sums {
    forced: Sum,
    played: Sum,
    action_mass: Sum,
    change: Sum,
}

impl Breakdown {
    /// Supply continuation values for each move, including moves with zero
    /// frequency. The callback receives the index in rows() and the reached
    /// row, whose source indexes the original (possibly longer) hand list.
    /// No result for an empty group, a missing input or a mismatched row.
    pub fn price<'a>(
        &self,
        group: &Group,
        mut payoff: impl FnMut(usize, &Row) -> Option<&'a [f64]>,
    ) -> Option<GroupValue> {
        let n = self.totals.len();
        let mut sums = vec![Sums::default(); n];
        let mut current = Sum::default();
        let mut share = Sum::default();
        let mut previous = None;
        for &i in &group.members {
            if previous.is_some_and(|old| i <= old) {
                return None;
            }
            previous = Some(i);
            let row = self.rows.get(i)?;
            let values = payoff(i, row)?;
            if values.len() != n || values.iter().any(|v| !v.is_finite()) {
                return None;
            }
            let joint = &self.mass[i * n..][..n];
            share.add(row.share);
            for (a, s) in sums.iter_mut().enumerate() {
                s.forced.add(row.share * values[a]);
                s.played.add(joint[a] * values[a]);
                s.action_mass.add(joint[a]);
                current.add(joint[a] * values[a]);
                // Subtract at each hand instead of comparing two nearly
                // equal aggregate values after adding the common pot.
                for (&mass, &alt) in joint.iter().zip(values) {
                    s.change.add(mass * (values[a] - alt));
                }
            }
        }
        let w = share.total();
        if w <= 0. || w != group.share || group.actions.len() != n {
            return None;
        }
        let current = current.total() / w;
        if !current.is_finite() {
            return None;
        }
        let mut actions = Vec::with_capacity(n);
        for s in sums {
            let always = s.forced.total() / w;
            let change = s.change.total() / w;
            let mass = s.action_mass.total();
            let played = (mass > 0.).then(|| s.played.total() / mass);
            if !always.is_finite() || !change.is_finite() || played.is_some_and(|v| !v.is_finite())
            {
                return None;
            }
            actions.push(MoveValue {
                always,
                played,
                change,
            });
        }
        Some(GroupValue { current, actions })
    }
}
