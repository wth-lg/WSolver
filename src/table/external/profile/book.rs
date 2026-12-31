//! Sparse preflop rows. A public history fixes the action count in
//! this game. Store counts, the own reach clock, one total per action
//! and one regret per action. Floating point values keep all 64 bits.
mod arena;
use super::{ACTIONS, CLASSES, Class, History, Position, Rule, Trace};
use arena::{Arena, Key};

// At most 100,000 batches. A traversal can visit a public history
// only once for its actor, so visits cannot exceed 20 million deals.
const UPDATE: u64 = 1 << 28;
const STAMP: u64 = 1 << 46;

fn policy(regret: &[u64], weights: &mut [f64]) {
    let mut sum = 0.;
    for (p, &r) in weights.iter_mut().zip(regret) {
        *p = f64::from_bits(r).max(0.);
        sum += *p;
    }
    if sum > 0. {
        for p in weights {
            *p /= sum;
        }
    } else {
        weights.fill(1. / weights.len() as f64);
    }
}

// The policy stays constant until the next update. Earlier actions
// can change in that interval. Their cumulative mass is the clock.
fn totals(data: &[u64], clock: f64, len: usize) -> [f64; ACTIONS] {
    let mut p = [0.; ACTIONS];
    let pending = (clock - f64::from_bits(data[1])).max(0.);
    let (old, regrets) = data[2..].split_at(len);
    policy(regrets, &mut p[..len]);
    for (x, &t) in p.iter_mut().zip(old) {
        *x = f64::from_bits(t) + pending * *x;
    }
    p
}

pub(super) struct Book {
    table: Arena,
    prefix: Vec<f64>,
    rule: Rule,
}

// Stop at the row budget, even when the full game is enormous. A
// heads-up fit can have only a handful of public decisions.
fn limit(pos: Position<'_>, remaining: &mut usize) {
    if pos.actor().is_none() {
        return;
    }
    *remaining -= 1;
    if *remaining == 0 {
        return;
    }
    for (_, child) in pos.choices() {
        limit(child, remaining);
        if *remaining == 0 {
            return;
        }
    }
}
impl Book {
    pub fn layout(bytes: usize) -> Result<(usize, usize, usize), &'static str> {
        Arena::layout(bytes)
    }
    pub fn new(
        rule: Rule,
        batches: u32,
        bytes: usize,
        root: Position<'_>,
    ) -> Result<Self, &'static str> {
        let count = Arena::layout(bytes)?.0.div_ceil(CLASSES);
        let mut left = count;
        limit(root, &mut left);
        let keys = (count - left) * CLASSES;
        Ok(Self {
            table: Arena::new(bytes, keys)?,
            prefix: rule.discounts(batches),
            rule,
        })
    }

    pub fn len(&self) -> usize {
        self.table.rows
    }

    // Rows are append-only and every offset follows at least one key word.
    // Zero means absent when the strategy was frozen at the start of a batch.
    pub fn current(&self, h: History, class: u8, w: &mut [f64]) -> u32 {
        if let Ok(i) = self.table.find(Key::new(h, class)) {
            policy(&self.table.data[i + 2 + w.len()..], w);
            i as u32
        } else {
            w.fill(1. / w.len() as f64);
            0
        }
    }

    pub fn add(
        &mut self,
        trace: &Trace,
        ids: &mut [u32],
        t: u32,
        batch: usize,
    ) -> Result<(), &'static str> {
        let weight = self.rule.weight(t) / batch as f64;
        let root = self.rule.mass(t);
        for (j, v) in trace.visits().iter().enumerate() {
            let len = v.changes().len();
            let i = if v.known != 0 {
                v.known as usize
            } else {
                self.table.index(Key::new(v.history, v.class), len)?
            };
            ids[j] = i as u32;
            let data = &mut self.table.data;
            let last = (data[i] / STAMP) as u32;
            if last != t {
                let clock = v.previous().map_or(root, |(p, a)| {
                    let parent = ids[p] as usize;
                    debug_assert_eq!(data[parent] / STAMP, u64::from(t));
                    f64::from_bits(data[parent + 2 + a])
                });
                let total = totals(&data[i..], clock, len);
                let row = &mut data[i..i + 2 + 2 * len];
                row[0] = row[0] % STAMP + UPDATE + u64::from(t) * STAMP;
                row[1] = clock.to_bits();
                let (old, regrets) = row[2..].split_at_mut(len);
                for (dst, n) in old.iter_mut().zip(total) {
                    *dst = n.to_bits();
                }
                if self.rule.clips() || !self.prefix.is_empty() {
                    let mut r = [0.; ACTIONS];
                    for (x, &raw) in r.iter_mut().zip(regrets.iter()) {
                        let value = f64::from_bits(raw);
                        *x = if self.rule.clips() {
                            value.max(0.)
                        } else {
                            value
                        };
                    }
                    Rule::discount(&mut r[..len], &self.prefix, last, t);
                    for (dst, n) in regrets.iter_mut().zip(r) {
                        *dst = n.to_bits();
                    }
                }
            }
            data[i] += 1;
            for (x, d) in data[i + 2 + len..].iter_mut().zip(v.changes()) {
                *x = (f64::from_bits(*x) + weight * d).to_bits();
            }
        }
        Ok(())
    }

    pub fn average(&self, h: History, class: u8, len: usize, clock: f64) -> Class {
        let mut total = [0.; ACTIONS];
        let (visits, updates) = if let Ok(i) = self.table.find(Key::new(h, class)) {
            let row = &self.table.data[i..];
            total = totals(row, clock, len);
            ((row[0] % UPDATE) as u32, (row[0] % STAMP / UPDATE) as u32)
        } else {
            total[..len].fill(clock / len as f64);
            (0, 0)
        };
        Class {
            visits,
            updates,
            mass: clock,
            len: len as u8,
            total,
        }
    }
}
