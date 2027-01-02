//! Select once, before allocating any ranks or private deals.
use super::{
    Board, Card, Cards, Dense, Estimate, Game, Layout, Measurement, Options, Scan, Scanned,
    Solution, Stats, Storage, check,
    profile::{Condition, Support},
    read::{Observe, Totals},
    terminal::{Leaf, Load},
};
use std::sync::atomic::AtomicBool;

/// Private data retained by a game built with [Layout::solve_auto].
pub enum Adaptive {
    Deals(Dense),
    Hands(Scanned),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evaluator {
    /// Precompute relative order for every legal triple.
    Deals,
    /// Sort private hands on each distinct final board.
    Hands,
}

#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub evaluator: Evaluator,
    pub estimate: Estimate,
    /// Visits to private deals or individual hands according to the evaluator.
    pub visits_per_pass: u64,
}

impl Selection {
    fn new<T: Storage>(evaluator: Evaluator, mut estimate: Estimate, visits_per_pass: u64) -> Self {
        // Conversion takes ownership after compiling the concrete table.
        let extra = size_of::<Game<Adaptive>>() - size_of::<Game<T>>();
        estimate.game.retained_bytes += extra;
        estimate.game.build_bytes = estimate.game.build_bytes.max(estimate.game.retained_bytes);
        estimate.solve.bytes += extra;
        Self {
            evaluator,
            estimate,
            visits_per_pass,
        }
    }
}

impl Layout {
    /// Prefer the representation that fits. When both fit, use the
    /// crossover measured by the three_tables example. On this Mac the
    /// dense table won at 21.6 deals per scanned hand and scans won at
    /// 29.7. Count extra rank scans on contested forced runouts.
    /// Use [Estimate::check] on the returned quote before allocating.
    pub fn select(&self, o: Options) -> Result<Selection, String> {
        let deals = self
            .estimate(o)
            .map(|q| Selection::new::<Dense>(Evaluator::Deals, q, self.stats().visits));
        let hands = self
            .estimate_scanned_for::<Adaptive>(o)
            .map(|(estimate, visits_per_pass)| Selection {
                evaluator: Evaluator::Hands,
                estimate,
                visits_per_pass,
            });
        let ok = |s: Selection| s.estimate.check(o.memory_mib).is_ok();
        match (deals, hands) {
            (Ok(d), Ok(h)) => {
                let pick = match (ok(d), ok(h)) {
                    (true, true) => d.visits_per_pass >= 25 * h.visits_per_pass,
                    (false, false) => {
                        d.estimate.check(crate::MAX_SOLVE_MIB).is_err()
                            || h.estimate.peak_bytes() < d.estimate.peak_bytes()
                    }
                    (d, _) => !d,
                };
                Ok(if pick { h } else { d })
            }
            (Ok(d), Err(_)) => Ok(d),
            (Err(_), h) => h,
        }
    }

    /// Select and check the full solve and measurement budget before
    /// building a game. [Layout::compile] and [Layout::compile_scanned]
    /// allow explicit control of the representation.
    pub fn solve_auto(
        self,
        o: Options,
        cancel: &AtomicBool,
        report: impl FnMut(Measurement) + Send,
    ) -> Result<Solution<Adaptive>, String> {
        check(cancel)?;
        let choice = self.select(o)?;
        choice.estimate.check(o.memory_mib)?;
        let (map, table) = match choice.evaluator {
            Evaluator::Deals => {
                let g = self.compile(o.workers, o.memory_mib, cancel)?;
                (g.map, Adaptive::Deals(g.table))
            }
            Evaluator::Hands => {
                let g = self.compile_scanned(o.workers, o.memory_mib, cancel)?;
                (g.map, Adaptive::Hands(g.table))
            }
        };
        Game {
            map,
            table,
            retained_bytes: choice.estimate.game.retained_bytes,
        }
        .solve(o, cancel, report)
    }
}

impl Game<Adaptive> {
    pub fn evaluator(&self) -> Evaluator {
        match &self.table {
            Adaptive::Deals(_) => Evaluator::Deals,
            Adaptive::Hands(_) => Evaluator::Hands,
        }
    }
}

impl Storage for Adaptive {
    fn cards(&self) -> &Cards {
        match self {
            Self::Deals(d) => d.cards(),
            Self::Hands(h) => h.cards(),
        }
    }
    fn mass(&self) -> f64 {
        match self {
            Self::Deals(d) => d.mass(),
            Self::Hands(h) => h.mass(),
        }
    }
}
impl Leaf for Adaptive {
    fn work(&self, stats: Stats) -> Load {
        match self {
            Self::Deals(d) => d.work(stats),
            Self::Hands(h) => h.work(stats),
        }
    }
    fn leaf(
        &self,
        id: usize,
        b: Board,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        scan: Option<&mut Scan>,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        match self {
            Self::Deals(d) => d.leaf(id, b, reach, out, scan, cancel),
            Self::Hands(h) => h.leaf(id, b, reach, out, scan, cancel),
        }
    }
}
impl Condition for Adaptive {
    fn support(
        &self,
        s: usize,
        b: &[Card],
        r: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Support, String> {
        match self {
            Self::Deals(d) => d.support(s, b, r, initial, cancel),
            Self::Hands(h) => h.support(s, b, r, initial, cancel),
        }
    }
}
impl Observe for Adaptive {
    fn totals(
        &self,
        id: Option<usize>,
        b: Board,
        r: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Totals, String> {
        match self {
            Self::Deals(d) => d.totals(id, b, r, initial, cancel),
            Self::Hands(h) => h.totals(id, b, r, initial, cancel),
        }
    }
}
