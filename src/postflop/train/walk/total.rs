//! Add a whole chance layer before dividing by the count of legal cards.
//! In locked solves small rounding differences can flip an almost tied
//! decision and distort its price. Widen the sum, including each member
//! of a shared orbit. Leave ordinary training on its original f32 path.

use super::{Cursor, Edge};
use std::ops::{Add, AddAssign};

pub(super) struct Total<'a> {
    row: &'a mut [f32],
    wide: &'a mut [f64],
}

impl<'a> Total<'a> {
    pub fn new(row: &'a mut [f32], scratch: &'a mut [f64]) -> (Self, &'a mut [f64]) {
        if scratch.is_empty() {
            row.fill(0.);
            (Self { row, wide: &mut [] }, scratch)
        } else {
            let (wide, next) = scratch.split_at_mut(row.len());
            wide.fill(0.);
            (Self { row, wide }, next)
        }
    }

    pub fn len(&self) -> usize {
        self.row.len()
    }

    pub fn add(&mut self, value: &[f32]) {
        if self.wide.is_empty() {
            add(self.row, value);
        } else {
            add(self.wide, value);
        }
    }

    pub fn restore(
        &mut self,
        parent: Cursor<'_>,
        id: usize,
        hero: usize,
        edge: &Edge<'_>,
        value: &[f32],
    ) -> usize {
        if self.wide.is_empty() {
            restore(parent, id, hero, edge, value, self.row)
        } else {
            restore(parent, id, hero, edge, value, self.wide)
        }
    }

    pub fn finish(self, denominator: usize) {
        if self.wide.is_empty() {
            for v in self.row {
                *v /= denominator as f32;
            }
        } else {
            for (v, sum) in self.row.iter_mut().zip(self.wide) {
                *v = (*sum / denominator as f64) as f32;
            }
        }
    }
}

fn add<T: AddAssign + From<f32>>(out: &mut [T], value: &[f32]) {
    for (dest, &v) in out.iter_mut().zip(value) {
        *dest += T::from(v);
    }
}

// Recursion only enters representative boards. Thus each member has at most
// one map here, in the current parent's suits. Add an orbit as a unit so a
// permutation of the private rows cannot perturb the next round's reaches.
fn restore<T: AddAssign + Add<Output = T> + From<f32>>(
    parent: Cursor<'_>,
    id: usize,
    hero: usize,
    edge: &Edge<'_>,
    value: &[f32],
    out: &mut [T],
) -> usize {
    let mut maps = edge.members().skip(1).map(|card| {
        parent
            .deal(id, card)
            .unwrap()
            .next
            .inverse_rows(hero)
            .into_iter()
            .flatten()
            .next()
            .unwrap()
    });
    match (maps.next(), maps.next()) {
        (None, _) => {
            add(out, value);
            1
        }
        (Some(a), None) => {
            // The same hand map applies independently to each value lane.
            for (row, sum) in value.chunks(a.len()).zip(out.chunks_mut(a.len())) {
                for i in 0..row.len() {
                    sum[i] += T::from(row[i]) + T::from(row[a[i] as usize]);
                }
            }
            2
        }
        (Some(a), Some(b)) => {
            // A three-card flop cannot be invariant under a transitive group
            // of four suits. Sort triples to make the sum invariant too.
            debug_assert!(maps.next().is_none());
            for (row, sum) in value.chunks(a.len()).zip(out.chunks_mut(a.len())) {
                for i in 0..row.len() {
                    let mut terms = [row[i], row[a[i] as usize], row[b[i] as usize]];
                    terms.sort_unstable_by(f32::total_cmp);
                    sum[i] += T::from(terms[0]) + T::from(terms[1]) + T::from(terms[2]);
                }
            }
            3
        }
    }
}
