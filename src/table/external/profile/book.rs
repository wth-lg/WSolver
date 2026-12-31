//! Store one row per observed (public history, starting class). Exact
//! key comparison resolves index collisions. Neither the public tree nor
//! the remaining 168 hands at a new decision require any allocation.

use super::{ACTIONS, Class, History, Rule, Trace};

#[derive(Clone, Copy, PartialEq)]
struct Key([u64; 4]);

impl Key {
    fn new(history: History, class: u8) -> Self {
        let mut words = history.0;
        words[3] |= u64::from(class) << 56;
        Self(words)
    }

    fn hash(self) -> usize {
        let [a, b, c, d] = self.0;
        let x = a ^ b.rotate_left(22) ^ c.rotate_left(43) ^ d.rotate_left(35);
        let y = x.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (y ^ (y >> 32)) as usize
    }
}

struct Row {
    key: Key,
    regret: [f64; ACTIONS],
    total: [f64; ACTIONS],
    accounted: f64,
    stamp: u32,
    updates: u32,
    visits: u32,
}

impl Row {
    fn policy(&self, weights: &mut [f64]) {
        let mut sum = 0.;
        for (p, r) in weights.iter_mut().zip(self.regret) {
            *p = r.max(0.);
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
    fn totals(&self, clock: f64, len: usize) -> [f64; ACTIONS] {
        let mut p = [0.; ACTIONS];
        self.policy(&mut p[..len]);
        for (x, t) in p.iter_mut().zip(self.total) {
            *x = t + (clock - self.accounted).max(0.) * *x;
        }
        p
    }
}

pub(super) struct Book {
    slots: Vec<u32>,
    rows: Vec<Row>,
    capacity: usize,
    prefix: Vec<f64>,
    rule: Rule,
}

impl Book {
    pub fn layout(bytes: usize) -> Result<(usize, usize, usize), &'static str> {
        // At most two thirds full. Entries are one-based indexes.
        let n = bytes / (size_of::<Row>() + 3 * size_of::<u32>());
        if n < 2 || n >= u32::MAX as usize {
            return Err("Choose a larger preflop memory budget.");
        }
        let count = (n * 3).div_ceil(2).next_power_of_two();
        Ok((n, count, n * size_of::<Row>() + count * size_of::<u32>()))
    }

    pub fn new(rule: Rule, batches: u32, bytes: usize) -> Result<Self, &'static str> {
        let (n, count, _) = Self::layout(bytes)?;
        let mut slots = Vec::new();
        let mut rows = Vec::new();
        slots
            .try_reserve_exact(count)
            .map_err(|_| "Cannot reserve the history index.")?;
        slots.resize(count, 0);
        rows.try_reserve_exact(n)
            .map_err(|_| "Cannot reserve the strategy rows.")?;
        Ok(Self {
            slots,
            rows,
            capacity: n,
            prefix: rule.discounts(batches),
            rule,
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    fn find(&self, key: Key) -> (usize, Option<usize>) {
        let mask = self.slots.len() - 1;
        let mut s = key.hash() & mask;
        loop {
            let id = self.slots[s];
            if id == 0 {
                return (s, None);
            }
            let i = id as usize - 1;
            if self.rows[i].key == key {
                return (s, Some(i));
            }
            s = (s + 1) & mask;
        }
    }

    fn index(&mut self, key: Key) -> Result<usize, &'static str> {
        let (s, exist) = self.find(key);
        if let Some(i) = exist {
            return Ok(i);
        }
        let i = self.rows.len();
        if i == self.capacity {
            return Err(
                "Preflop strategy memory is full. Reduce the menu, use fewer deals or allow more memory.",
            );
        }
        self.rows.push(Row {
            key,
            regret: [0.; ACTIONS],
            total: [0.; ACTIONS],
            accounted: 0.,
            stamp: 0,
            updates: 0,
            visits: 0,
        });
        self.slots[s] = (i + 1) as u32;
        Ok(i)
    }

    pub fn current(&self, h: History, class: u8, w: &mut [f64]) {
        if let (_, Some(i)) = self.find(Key::new(h, class)) {
            self.rows[i].policy(w);
        } else {
            w.fill(1. / w.len() as f64);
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
            let i = self.index(Key::new(v.history, v.class))?;
            ids[j] = i as u32;
            if self.rows[i].stamp != t {
                let clock = v.previous().map_or(root, |(p, a)| {
                    let parent = &self.rows[ids[p] as usize];
                    debug_assert_eq!(parent.stamp, t);
                    parent.total[a]
                });
                let r = &mut self.rows[i];
                r.total = r.totals(clock, v.changes().len());
                r.accounted = clock;
                // Deferred clipping represents max(R,0) after the entire
                // preceding reduction. The policy always sees positive R.
                if self.rule.clips() {
                    for x in &mut r.regret {
                        *x = x.max(0.);
                    }
                }
                Rule::discount(&mut r.regret, &self.prefix, r.stamp, t);
                r.stamp = t;
                r.updates += 1;
            }
            let r = &mut self.rows[i];
            r.visits += 1;
            for (x, d) in r.regret.iter_mut().zip(v.changes()) {
                *x += weight * d;
            }
        }
        Ok(())
    }

    pub fn average(&self, h: History, class: u8, len: usize, clock: f64) -> Class {
        let mut total = [0.; ACTIONS];
        let (visits, updates) = if let (_, Some(i)) = self.find(Key::new(h, class)) {
            let r = &self.rows[i];
            total = r.totals(clock, len);
            (r.visits, r.updates)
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
