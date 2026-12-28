//! The strategy changes only between batches. Once the batch has been
//! evaluated, all updates for a seat and starting class are independent
//! of the other classes. All earlier moves by that seat are in the same
//! group, including moves before the flop.

use super::{
    AtomicBool, DECISIONS, Delta, FEATURES, Ledger, Ordering, Plan, Row, Rule, normalize, rule,
    uniform,
};
use crate::table::heads_up::CLASSES;
use rayon::prelude::*;

pub(super) const GROUPS: usize = CLASSES * 3;
const END: usize = usize::MAX;
const _: () = assert!(DECISIONS * FEATURES <= u16::MAX as usize);

// Store the three floating point changes separately from the short row
// numbers and flags to avoid alignment padding for each decision.
#[derive(Clone)]
pub(super) struct Sample {
    pub group: [usize; 3],
    next: [usize; 3],
    pub changes: [[f64; 3]; DECISIONS],
    pub delta: [Delta; DECISIONS],
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            group: [0; 3],
            next: [END; 3],
            changes: [[0.; 3]; DECISIONS],
            delta: [Delta::default(); DECISIONS],
        }
    }
}

pub(super) struct Group<'a> {
    pub rows: &'a mut [Row],
    ledger: &'a mut [Ledger],
    touched: &'a mut [u16],
    head: usize,
}

pub(super) struct Layout {
    // First row and step between features, zero step before the flop.
    starts: Vec<usize>,
    positions: [(usize, usize); DECISIONS],
    by_seat: [Vec<usize>; 3],
}

pub(super) fn group_id(actor: usize, key: usize) -> usize {
    (key % CLASSES) * 3 + actor
}

impl Layout {
    pub fn new(plan: &Plan) -> (Self, Vec<Row>) {
        let mut positions = [(0, 0); DECISIONS];
        let mut by_seat: [Vec<usize>; 3] = Default::default();
        let mut widths = [[0; 2]; 3];
        for b in &plan.branches {
            widths[b.actor][b.flop as usize] += 1;
        }

        // Keep all decisions with the same visible cards next to each other.
        let mut next = [[0; 2]; 3];
        let mut templates = widths.map(|[pre, post]| {
            vec![
                Row {
                    mix: [0.; 3],
                    len: 0,
                    coverage: Default::default()
                };
                pre + FEATURES * post
            ]
        });
        for (i, b) in plan.branches.iter().enumerate() {
            let [pre, post] = widths[b.actor];
            let offset = &mut next[b.actor][b.flop as usize];
            let (base, step) = if b.flop {
                (pre + *offset, post)
            } else {
                (*offset, 0)
            };
            *offset += 1;
            positions[i] = (base, step);
            by_seat[b.actor].push(i);
            for feature in 0..b.rows() / CLASSES {
                templates[b.actor][base + step * feature] = Row {
                    mix: uniform(b.len),
                    len: b.len as u8,
                    coverage: Default::default(),
                };
            }
        }

        let mut rows = Vec::with_capacity(plan.rows);
        let mut starts = Vec::with_capacity(GROUPS + 1);
        for g in 0..GROUPS {
            starts.push(rows.len());
            rows.extend_from_slice(&templates[g % 3]);
        }
        starts.push(rows.len());
        (
            Self {
                positions,
                by_seat,
                starts,
            },
            rows,
        )
    }

    // Split three large buffers once to avoid hundreds of small allocations.
    pub fn split<'a>(
        &self,
        mut rows: &'a mut [Row],
        mut ledger: &'a mut [Ledger],
        mut touched: &'a mut [u16],
    ) -> Vec<Group<'a>> {
        let mut groups = Vec::with_capacity(GROUPS);
        for pair in self.starts.windows(2) {
            let count = pair[1] - pair[0];
            let (r, rest) = rows.split_at_mut(count);
            rows = rest;
            let (l, rest) = ledger.split_at_mut(count);
            ledger = rest;
            let (t, rest) = touched.split_at_mut(count);
            touched = rest;
            groups.push(Group {
                rows: r,
                ledger: l,
                touched: t,
                head: END,
            });
        }
        groups
    }

    pub fn id(&self, branch: usize, key: usize) -> usize {
        let (base, step) = self.positions[branch];
        base + step * (key / CLASSES)
    }

    pub fn update(
        &self,
        plan: &Plan,
        groups: &mut [Group],
        batch: &mut [Sample],
        rule: Rule,
        t: u32,
        prefix: &[f64],
    ) {
        // Prepend in reverse so every row receives contributions in the
        // original deal order. A sample participates in three lists.
        for (j, s) in batch.iter_mut().enumerate().rev() {
            for a in 0..3 {
                s.next[a] = std::mem::replace(&mut groups[s.group[a]].head, j);
            }
        }
        let weight = rule.weight(t) / batch.len() as f64;
        groups.par_iter_mut().enumerate().for_each(|(g, group)| {
            let actor = g % 3;
            let mut count = 0;
            while let Some(s) = batch.get(group.head) {
                group.head = s.next[actor];
                for &i in &self.by_seat[actor] {
                    let item = s.delta[i];
                    let id = usize::from(item.row);
                    let slot = &mut group.ledger[id];
                    if slot.stamp != t {
                        rule::discount(&mut slot.regret, prefix, slot.stamp, t);
                        let prev = plan.branches[i]
                            .prior
                            .map(|(p, a)| (usize::from(s.delta[p].row), a));
                        group.accrue(rule, id, prev, t);
                        group.touched[count] = item.row;
                        count += 1;
                    }
                    let c = &mut group.rows[id].coverage;
                    c.dealt += 1;
                    c.counterfactual += u32::from(item.counterfactual);
                    c.reached += u32::from(item.reached);
                    for (r, d) in group.ledger[id].regret.iter_mut().zip(s.changes[i]) {
                        *r += weight * d;
                    }
                }
            }
            for &id in &group.touched[..count] {
                let id = usize::from(id);
                let r = &mut group.ledger[id].regret;
                if rule.clips() {
                    for x in r.iter_mut() {
                        *x = x.max(0.);
                    }
                }
                let row = &mut group.rows[id];
                row.mix = normalize(*r, row.len as usize);
            }
        });
    }

    pub fn finish(
        &self,
        plan: &Plan,
        groups: &mut [Group],
        rule: Rule,
        t: u32,
        cancel: &AtomicBool,
    ) -> bool {
        for (g, group) in groups.iter_mut().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            for &i in &self.by_seat[g % 3] {
                let b = plan.branches[i];
                for k in (0..b.rows()).step_by(CLASSES) {
                    let id = self.id(i, k);
                    if group.ledger[id].stamp != t {
                        let prev = b.prior.map(|(p, a)| (self.id(p, k), a));
                        group.accrue(rule, id, prev, t);
                    }
                    group.rows[id].mix = normalize(group.ledger[id].total, b.len);
                }
            }
        }
        true
    }

    pub fn collect(&self, plan: &Plan, grouped: &[Row]) -> Vec<Row> {
        let mut rows = Vec::with_capacity(plan.rows);
        for (i, b) in plan.branches.iter().enumerate() {
            for k in 0..b.rows() {
                rows.push(grouped[self.starts[group_id(b.actor, k)] + self.id(i, k)]);
            }
        }
        rows
    }
}

impl Group<'_> {
    // Between visits the local strategy stays fixed but the probability
    // of reaching this row can change. Integrate the difference in the
    // parent's cumulative action mass, visiting the parent first.
    fn accrue(&mut self, rule: Rule, id: usize, prev: Option<(usize, usize)>, t: u32) {
        let reach = if let Some((i, a)) = prev {
            let parent = &self.ledger[i];
            debug_assert_eq!(parent.stamp, t);
            parent.total[a]
        } else {
            rule.mass(t)
        };
        let s = &mut self.ledger[id];
        for (total, p) in s.total.iter_mut().zip(self.rows[id].mix) {
            *total += (reach - s.accounted) * p;
        }
        s.accounted = reach;
        s.stamp = t;
    }
}
