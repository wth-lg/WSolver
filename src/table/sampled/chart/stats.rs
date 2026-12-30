use super::{ACTIONS, CLASSES, Chart, Combo, Conditional, Estimate, Outcome, Row};
use crate::table::heads_up::class_index;
use crate::table::sampled::{Coverage, Decision, Hand, evaluate::Interval};

fn class(id: u16) -> usize {
    class_index(id as usize).expect("valid private hand")
}

// The diagonal holds action prices, the lower triangle paired differences.
fn slot(i: usize, j: usize) -> usize {
    i * (i + 1) / 2 + j
}

impl Conditional {
    /// Estimate of forcing column a minus forcing b, paired on each common
    /// deal. None for a missing column. The SE uses the same weights as EV.
    pub fn difference(&self, a: usize, b: usize) -> Option<Estimate> {
        self.values.get(a)?;
        self.values.get(b)?;
        if a == b {
            return Some(Estimate {
                ticks: 0.,
                standard_error: self.values[a].standard_error.map(|_| 0.),
            });
        }
        let (i, j) = (a.max(b), a.min(b));
        let mut pair = *self.differences.get(i * (i - 1) / 2 + j)?;
        if a < b {
            pair.ticks = -pair.ticks;
        }
        Some(pair)
    }
}

#[derive(Clone, Copy, Default)]
struct Moment {
    mean: f64,
    square_mean: f64,
    m2: f64,
}

impl Moment {
    fn add(&mut self, x: f64, share: f64, square_share: f64, old_squares: f64) {
        self.mean += share * (x - self.mean);
        // Center squared-weight residuals online to avoid subtracting large raw moments.
        let delta = x - self.square_mean;
        self.square_mean += square_share * delta;
        self.m2 += old_squares * square_share * delta * delta;
    }

    fn estimate(self, row: &Row, squares: f64) -> Estimate {
        let n = f64::from(row.reached);
        let standard_error = (n > 1.).then(|| {
            let residual = self.m2 + squares * (self.square_mean - self.mean).powi(2);
            (residual * n / (n - 1.)).sqrt() / row.weight
        });
        Estimate {
            ticks: self.mean,
            standard_error,
        }
    }
}

#[derive(Default)]
pub(in crate::table) struct Accumulator {
    row: Row,
    squares: f64,
    supported: f64,
    prefix: u32,
    actor: u32,
    suffix: u32,
    mix: [f64; ACTIONS],
    stats: [Moment; ACTIONS * (ACTIONS + 1) / 2],
}

impl Accumulator {
    fn train(&mut self, h: &Hand) {
        self.include(h.coverage, 1);
    }

    // Count deals once for a shared strategy row even if it covers several suits.
    pub(in crate::table) fn include(&mut self, coverage: Coverage, combos: usize) {
        self.row.combos += combos;
        if coverage.counterfactual > 0 {
            self.row.trained += combos;
        }
        let c = &mut self.row.training;
        c.dealt += coverage.dealt;
        c.counterfactual += coverage.counterfactual;
        c.reached += coverage.reached;
    }

    fn add(&mut self, h: &Hand, o: &Outcome) {
        self.record(&h.strategy, !h.policy_trained, o);
    }

    pub(in crate::table) fn weight(&self) -> f64 {
        self.row.weight
    }

    pub(in crate::table) fn record(&mut self, strategy: &[f64], actor: bool, o: &Outcome) {
        let w = o.weight;
        self.observe(w, &o.ticks[..strategy.len()]);
        if w == 0. {
            return;
        }
        self.prefix += u32::from(o.prefix);
        self.actor += u32::from(actor);
        self.suffix += u32::from(o.suffix);
        if !actor && !o.prefix && !o.suffix {
            self.supported += w;
        }
        let share = w / self.row.weight;
        for (i, p) in strategy.iter().enumerate() {
            self.mix[i] += share * (p - self.mix[i]);
        }
    }

    // Record paired payoffs even when there is no strategy mix, as in
    // a comparison of two fitted deviations on the same deal.
    pub(in crate::table::sampled) fn observe(&mut self, w: f64, ticks: &[f64]) {
        self.row.dealt += 1;
        if w == 0. {
            return;
        }
        self.row.reached += 1;
        self.row.weight += w;
        let old_squares = self.squares;
        self.squares += w * w;
        let share = w / self.row.weight;
        let square_share = w * w / self.squares;
        for (i, &x) in ticks.iter().enumerate() {
            for (j, &y) in ticks[..=i].iter().enumerate() {
                let x = if i == j { x } else { x - y };
                self.stats[slot(i, j)].add(x, share, square_share, old_squares);
            }
        }
    }

    pub(in crate::table) fn finish(mut self, total: f64, actions: usize) -> Row {
        let w = self.row.weight;
        if w > 0. {
            let mut values = Vec::with_capacity(actions);
            let mut differences = Vec::with_capacity(actions * (actions - 1) / 2);
            let estimate = |i, j| self.stats[slot(i, j)].estimate(&self.row, self.squares);
            for i in 0..actions {
                values.push(estimate(i, i));
                for j in 0..i {
                    differences.push(estimate(i, j));
                }
            }
            self.row.conditional = Some(Conditional {
                share: w / total,
                effective_samples: w * w / self.squares,
                prefix_fallback: self.prefix,
                actor_fallback: self.actor,
                suffix_fallback: self.suffix,
                supported_share: self.supported / w,
                mix: (self.actor == 0).then(|| self.mix[..actions].to_vec()),
                values,
                differences,
            });
        }
        self.row
    }
}

pub(super) struct Rows {
    hands: Vec<Accumulator>,
    classes: Vec<Accumulator>,
    total: Accumulator,
}

impl Rows {
    pub fn new(d: &Decision) -> Self {
        let blank = |n| (0..n).map(|_| Accumulator::default()).collect::<Vec<_>>();
        let mut rows = Self {
            hands: blank(d.hands.len()),
            classes: blank(CLASSES),
            total: Accumulator::default(),
        };
        for (h, row) in d.hands.iter().zip(&mut rows.hands) {
            row.train(h);
            rows.classes[class(h.combo)].train(h);
            rows.total.train(h);
        }
        rows
    }

    pub fn add(&mut self, d: &Decision, o: &Outcome) {
        let h = &d.hands[o.hand];
        self.hands[o.hand].add(h, o);
        self.classes[class(h.combo)].add(h, o);
        self.total.add(h, o);
    }

    pub fn finish(self, seed: u64, interval: Interval, d: &Decision) -> Chart {
        let w = self.total.row.weight;
        let finish = |a: Accumulator| a.finish(w, d.actions.len());
        let combos = d
            .hands
            .iter()
            .zip(self.hands)
            .map(|(h, row)| Combo {
                combo: h.combo,
                class: class(h.combo),
                row: finish(row),
            })
            .collect();
        let classes = self.classes.into_iter().map(finish).collect();
        Chart {
            seed,
            interval,
            node: d.node,
            actor: d.actor,
            actions: d.actions.clone(),
            combos,
            classes,
            total: finish(self.total),
        }
    }
}
