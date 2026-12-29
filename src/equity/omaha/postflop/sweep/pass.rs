use super::super::{Branch, Node};
use super::train::{Cell, Discount};
use super::{Metric, Offset, Prepared, SCALE, Value};
use std::{
    cmp::Ordering,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

// Compensate for small chances and cancellation between wins and losses.
#[derive(Clone, Copy, Default)]
struct Sum(f64, f64);

impl Sum {
    fn add(&mut self, x: f64) {
        let s = self.0 + x;
        self.1 += if self.0.abs() >= x.abs() {
            (self.0 - s) + x
        } else {
            (x - s) + self.0
        };
        self.0 = s;
    }

    fn total(self) -> f64 {
        self.0 + self.1
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Payoff {
    profile: Sum,
    response: Sum,
}

// Resolve terminal utility outside the world loop. The chip specialization
// keeps the original arithmetic in both training and evaluation.
pub(super) trait Utility: Copy + Send + Sync {
    fn payoff(self, node: Node<'_>, order: Ordering, seat: usize) -> Result<f64, &'static str>;
    fn weight(self, value: f64, reach: f64) -> Result<f64, &'static str>;
    fn amount(self, value: f64, mass: f64) -> Result<f64, &'static str>;
    fn gain(self, own: f64, prob: f64, delta: f64) -> Result<f64, &'static str>;
}

#[derive(Clone, Copy)]
pub(super) struct Chips;

impl Utility for Chips {
    fn payoff(self, node: Node<'_>, order: Ordering, seat: usize) -> Result<f64, &'static str> {
        Ok(node.net(order)?[seat] as f64)
    }

    fn weight(self, value: f64, reach: f64) -> Result<f64, &'static str> {
        Ok(value * reach)
    }

    fn amount(self, value: f64, mass: f64) -> Result<f64, &'static str> {
        Ok(value / mass)
    }

    fn gain(self, own: f64, prob: f64, delta: f64) -> Result<f64, &'static str> {
        Ok(own * prob * delta)
    }
}

type Previous = Option<(Branch, usize)>;

// A seat owns disjoint rows. Only opponent decisions need a fresh mass
// vector. All sibling actions reuse the same tail of the scratch buffer.
pub(super) struct Pass<'a, U> {
    game: &'a Prepared<'a>,
    utility: U,
    seat: usize,
    base: Offset,
    rows: &'a mut [Metric],
    values: &'a mut [f64],
    cancel: &'a AtomicBool,
    cells: Vec<Payoff>,
    pub(super) learning: Vec<Cell>,
    pub(super) predictive: bool,
    discount: Option<Discount>,
    root: Payoff,
    gain: Sum,
}

impl<'a, U: Utility> Pass<'a, U> {
    pub(super) fn new(
        game: &'a Prepared<'a>,
        seat: usize,
        base: Offset,
        rows: &'a mut [Metric],
        values: &'a mut [f64],
        cancel: &'a AtomicBool,
        utility: U,
    ) -> Self {
        Self {
            game,
            utility,
            seat,
            base,
            rows,
            cells: Vec::with_capacity(values.len()),
            learning: Vec::new(),
            predictive: false,
            discount: None,
            values,
            cancel,
            root: Payoff::default(),
            gain: Sum::default(),
        }
    }

    // Training borrows the action-price buffer. A measurement returns it
    // to the report and keeps the forecasts in the consumed profile sums.
    // Freeze reads them before the next run clears this seat's cells.
    pub(super) fn forecast(&self, i: usize) -> f64 {
        debug_assert!(self.predictive);
        if self.discount.is_some() {
            self.values[i]
        } else {
            self.cells[i].profile.0
        }
    }

    pub(super) fn fixed(&self, index: usize) -> bool {
        self.rows[index - self.base.row].locked()
    }

    pub(super) fn run(
        &mut self,
        policy: &[f64],
        buffer: &mut [f64],
        discount: Option<Discount>,
    ) -> Result<(), &'static str> {
        // Updates consume every profile sum, leaving fresh cells. Only
        // the first pass and a preceding measurement need a full reset.
        if self.discount.is_none() {
            self.cells.clear();
            self.cells.resize(self.values.len(), Payoff::default());
        }
        self.discount = discount;
        self.root = Payoff::default();
        self.gain = Sum::default();
        let worlds = self.game.deals.worlds();
        let (mass, scratch) = buffer.split_at_mut(worlds.len());
        for (m, w) in mass.iter_mut().zip(worlds) {
            *m = w.probability * SCALE;
        }
        self.visit(policy, self.game.tree().root(), None, mass, scratch)
    }

    // Only a measured profile needs to fit in the caller's units. A transient
    // training value can underflow on conversion even when its regrets fit.
    pub(super) fn value(&self) -> Result<Value, &'static str> {
        debug_assert!(self.discount.is_none());
        Ok(Value {
            ev: self.utility.amount(self.root.profile.total(), SCALE)?,
            best_response_ev: self.utility.amount(self.root.response.total(), SCALE)?,
            gain: self.utility.amount(self.gain.total(), SCALE)?,
        })
    }

    fn terminal(
        &mut self,
        node: Node<'_>,
        prev: Previous,
        mass: impl Iterator<Item = Result<f64, &'static str>>,
    ) -> Result<(), &'static str> {
        let price = |order| self.utility.payoff(node, order, self.seat);
        let pay = [
            price(Ordering::Less)?,
            price(Ordering::Equal)?,
            price(Ordering::Greater)?,
        ];
        for (i, (w, m)) in self.game.deals.worlds().iter().zip(mass).enumerate() {
            let value = self.utility.weight(pay[(w.order as i8 + 1) as usize], m?)?;
            self.credit(prev, i, value, value);
        }

        Ok(())
    }

    fn visit(
        &mut self,
        policy: &[f64],
        node: Node<'_>,
        prev: Previous,
        mass: &[f64],
        scratch: &mut [f64],
    ) -> Result<(), &'static str> {
        if self.cancel.load(Relaxed) {
            return Err("Cancelled.");
        }
        let Some((b, index)) = self.game.branch(node.index()) else {
            return self.terminal(node, prev, mass.iter().copied().map(Ok));
        };
        if b.slot / 3 != self.seat {
            if b.width == 1 {
                return self.visit(
                    policy,
                    node.choices().next().unwrap().1,
                    prev,
                    mass,
                    scratch,
                );
            }
            let (next, tail) = scratch.split_at_mut(mass.len());
            for (a, (_, child)) in node.choices().enumerate() {
                let weights = mass.iter().zip(&index.local).map(|(&m, &r)| {
                    let p = policy[b.first.cell + r as usize * b.width + a];
                    product(m, p)
                });
                if self.game.nodes[child.index()].is_none() {
                    if self.cancel.load(Relaxed) {
                        return Err("Cancelled.");
                    }
                    // A terminal consumes reach once. Skip the round trip through scratch.
                    self.terminal(child, prev, weights)?;
                    continue;
                }
                for (out, weight) in next.iter_mut().zip(weights) {
                    *out = weight?;
                }
                self.visit(policy, child, prev, next, tail)?;
            }
            return Ok(());
        }

        // Every member of a row remembers the same earlier own actions.
        // Read their frequency once, even when this row is off policy.
        for (i, g) in index.groups.iter().enumerate() {
            if i % 4096 == 0 && self.cancel.load(Relaxed) {
                return Err("Cancelled.");
            }
            let own = if let Some((parent, a)) = prev {
                let r = self.game.indexes[parent.slot].local[g.worlds[0] as usize] as usize;
                let prior = self.rows[parent.first.row - self.base.row + r];
                product(prior.own, policy[prior.first + a])?
            } else {
                1.
            };
            let mut sum = Sum::default();
            if self.discount.is_none() {
                for &w in g.worlds {
                    sum.add(mass[w as usize]);
                }
            }
            let row = &mut self.rows[b.first.row - self.base.row + i];
            row.first = b.first.cell + i * b.width;
            row.own = own;
            row.mass = sum.total();
        }
        for (a, (_, child)) in node.choices().enumerate() {
            self.visit(policy, child, Some((b, a)), mass, scratch)?;
        }
        if self.game.betting.locks.is_empty() {
            self.reduce::<false>(b, prev, policy)
        } else {
            self.reduce::<true>(b, prev, policy)
        }
    }

    fn reduce<const LOCKS: bool>(
        &mut self,
        b: Branch,
        prev: Previous,
        policy: &[f64],
    ) -> Result<(), &'static str> {
        let index = &self.game.indexes[b.slot];
        // All continuations now contribute to the same action cells.
        // Optimize once per visible row before returning to the prior action.
        for (i, g) in index.groups.iter().enumerate() {
            if i % 4096 == 0 && self.cancel.load(Relaxed) {
                return Err("Cancelled.");
            }
            let row = &mut self.rows[b.first.row - self.base.row + i];
            let start = row.first - self.base.cell;
            let q = &mut self.cells[start..][..b.width];
            let p = &policy[row.first..][..b.width];
            let mut value = Sum::default();
            let locked = LOCKS && row.locked();
            let mut best = f64::NEG_INFINITY;
            for (a, cell) in q.iter_mut().enumerate() {
                let v = cell.profile.total();
                value.add(self.utility.weight(v, p[a])?);
                if self.discount.is_none() {
                    if self.predictive {
                        cell.profile = Sum(self.values[start + a], 0.);
                    }
                    self.values[start + a] = if row.mass > 0. {
                        self.utility.amount(v, row.mass)?
                    } else {
                        0.
                    };
                    if !locked && cell.response.total() > best {
                        best = cell.response.total();
                        row.best = a;
                    }
                }
            }
            let value = value.total();
            if locked {
                // The actor cannot improve at this decision, but may
                // still respond optimally after any forced action.
                let mut response = Sum::default();
                if self.discount.is_some() {
                    for cell in q {
                        cell.profile = Sum::default();
                    }
                } else {
                    for (cell, &prob) in q.iter().zip(p) {
                        response.add(self.utility.weight(cell.response.total(), prob)?);
                    }
                }
                self.credit(prev, g.worlds[0] as usize, value, response.total());
                continue;
            }
            if let Some(d) = self.discount {
                // This seat still uses its own pre-update policy. The action
                // totals already contain chance and all opposing reach.
                for (a, cell) in q.iter_mut().enumerate() {
                    if let Some(next) = self.learning[start + a].update(
                        d,
                        std::mem::take(&mut cell.profile).total() - value,
                        row.own * p[a],
                    ) {
                        self.values[start + a] = next;
                    }
                }
                self.credit(prev, g.worlds[0] as usize, value, 0.);
                continue;
            }
            // The reach-weighted local gains telescope to BR minus profile EV.
            for (cell, &prob) in q.iter().zip(p) {
                let delta = best - cell.response.total();
                self.gain.add(self.utility.gain(row.own, prob, delta)?);
            }
            self.credit(prev, g.worlds[0] as usize, value, best);
        }
        Ok(())
    }

    // Counterfactual mass already includes every intervening opponent action.
    // Perfect recall gives even a later board group a unique parent action.
    fn credit(&mut self, prev: Previous, world: usize, value: f64, best: f64) {
        let out = if let Some((b, a)) = prev {
            let r = self.game.indexes[b.slot].local[world] as usize;
            &mut self.cells[b.first.cell - self.base.cell + r * b.width + a]
        } else {
            &mut self.root
        };
        out.profile.add(value);
        if self.discount.is_none() {
            out.response.add(best);
        }
    }
}

fn product(m: f64, p: f64) -> Result<f64, &'static str> {
    let result = m * p;
    if result == 0. && m > 0. && p > 0. {
        return Err("A positive strategy reach is too small to represent.");
    }
    Ok(result)
}
