//! Fit against each continuation, then switch one player at a time on fresh deals.
use super::super::{
    Plan, Sampler,
    chart::{Accumulator, Estimate},
    evaluate::{BLOCK, Fit, Frozen, Interval, Options, Scoring, draw},
    plan::{Branch, STACK},
};
use super::{CLASSES, Continuation, Decision, MASKS, Profile, SEATS, reach::Reach};
use crate::table::{MAX_SEATS, deals::sample::Sample};
use std::sync::atomic::{AtomicBool, Ordering};

/// Two separately fitted alternatives, each tested against its own
/// opponents. The estimates are signed changes in net ticks. A negative
/// gain means the fitted alternative did worse on the test deals.
#[derive(Debug, PartialEq)]
pub struct Gains {
    pub original: Estimate,
    pub retrained: Estimate,
    /// Retrained gain minus original gain, paired within each legal deal.
    pub difference: Estimate,
    /// Number of decision and class pairs with positive fit reach in
    /// the original and the retrained game, in that order.
    pub fitted: [usize; 2],
}

#[derive(Debug, PartialEq)]
pub struct Challenge {
    pub seed: u64,
    pub root: usize,
    pub fit: Interval,
    pub test: Interval,
    /// Effective test count after conditioning on the fixed opening line.
    pub effective_samples: f64,
    pub seats: [Gains; SEATS],
}

struct Line<'a> {
    base: &'a Profile,
    rows: Vec<&'a Decision>,
    weights: &'a Reach,
}
impl Frozen for Line<'_> {
    const FIXED_SEATS: Option<usize> = Some(SEATS);
    fn root_weight(&self, hands: &[usize]) -> Option<f64> {
        Some(
            hands
                .iter()
                .enumerate()
                .map(|(i, &h)| self.weights.0[i][h])
                .product(),
        )
    }
    fn strategy(&self, index: usize, hand: usize) -> &[f64] {
        self.rows[index].classes[hand].strategy()
    }
    fn settlements(
        &self,
        plan: &Plan,
        deal: &Sample,
    ) -> impl Iterator<Item = (usize, [i64; MAX_SEATS])> {
        self.base.settlements(plan, deal)
    }
}

struct Switch {
    actions: Vec<Option<usize>>,
    counts: [usize; SEATS],
}

fn select(plan: &Plan, fit: Fit, stop: &AtomicBool) -> Option<Switch> {
    let mut actions = vec![None; plan.rows];
    let mut counts = [0; SEATS];
    fit.select_columns(plan, stop, |i, hands, a| {
        let b = &plan.branches[i];
        let row = b.row + hands[0];
        if fit.samples(row) > 0 {
            actions[row] = Some(a);
            counts[b.actor] += 1;
        }
    })?;
    Some(Switch { actions, counts })
}

const LANES: usize = 8;
const LIMIT: u64 = 2_000_000_000;

// Fixed reduction work and cost per proposal across both profiles.
fn work(nodes: usize, branches: usize) -> (u64, u64) {
    let leaves = nodes - branches;
    let hands = SEATS * CLASSES;
    let rows = branches * CLASSES;
    (
        2 * (hands * (nodes + leaves * LANES) + rows * (LANES + 1)) as u64,
        2 * (2 * nodes + 16 * SEATS + MASKS) as u64,
    )
}

impl Continuation {
    pub(super) fn test_options(&self) -> Options {
        let options = self.options();
        let decisions = self.decisions();
        let nodes = 1 + decisions.iter().map(|d| d.actions.len()).sum::<usize>();
        let (fixed, each) = work(nodes, decisions.len());
        // Fit twice as many deals as we score. Round down to whole blocks.
        let blocks = (LIMIT - fixed) / (3 * each * BLOCK as u64);
        let test = (blocks.min(192) * BLOCK as u64) as u32;
        Options {
            fit: 2 * test,
            test,
            threads: options.threads,
            max_memory_mb: options.max_memory_mb,
        }
    }

    fn challenge_plan(&self, o: Options) -> Result<Plan<'_>, String> {
        let p = self.original();
        let tree = p.tree();
        let n = tree.node_count();
        let lanes = LANES;
        let (branches, leaves) = Branch::below(
            tree,
            self.root(),
            n - p.decisions.len(),
            |_| CLASSES,
            |_| CLASSES,
        );
        let nodes = branches.len() + leaves.len();
        let rows = branches.len() * CLASSES;
        let hands = SEATS * CLASSES;
        let attempts = u64::from(o.fit) + u64::from(o.test);
        let (fixed, each) = work(nodes, branches.len());
        let work = fixed + each * attempts;
        if work > LIMIT {
            return Err(format!(
                "{work} work units exceed 2000000000. Reduce fit or test deals."
            ));
        }
        // Plan and private sampler, both response tables, and both phases'
        // scratch. Per-lane node arrays use the original public indices.
        let bytes = (2 << 20)
            + o.threads * STACK
            + n * 1024
            + BLOCK * size_of::<Sample>()
            + 2 * (rows * size_of::<Option<usize>>()
                + BLOCK * MAX_SEATS * 16
                + lanes * (8 * hands * leaves.len() + 4 * rows + 24 * MAX_SEATS * n));
        if bytes > o.max_memory_mb << 20 {
            return Err(format!(
                "Estimated {bytes} bytes exceed the {} MiB comparison budget.",
                o.max_memory_mb
            ));
        }
        Ok(Plan {
            tree,
            branches,
            leaves,
            lanes,
            rows,
            local: vec![p.classes.map(usize::from); SEATS],
            classes: None,
            cells: (nodes - 1) * CLASSES,
        })
    }

    /// Test both profiles conditional on the same original line. For each
    /// player, choose a response by public decision and own class on the fit
    /// interval. Unseen rows keep that player's policy. Score one switch at
    /// a time on the following interval. Reserve any chart deals with `skip`
    /// after [Self::proposals]. The same options replay the same intervals.
    ///
    /// These are sample estimates for fitted policies, not equilibrium bounds.
    /// Standard errors exclude uncertainty in both training and fitting.
    pub fn challenge(
        &self,
        skip: u64,
        o: Options,
        stop: &AtomicBool,
    ) -> Result<Option<Challenge>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let start = self.proposals().end.saturating_add(skip);
        o.validate(start)?;
        let plan = self.challenge_plan(o)?;
        let p = self.original();
        let seed = p.options.seed;
        let mut source = Sampler::uniform(SEATS, seed, start)?;
        let mut weights = Reach::new(p.earlier(self.root()).into_iter());
        let tickets = weights.tickets(&p.classes, &mut source)?;
        // The seat changing play can deviate only from this decision onward.
        // Include even its OWN earlier action probabilities in the deal weight.
        weights.correct(&tickets);
        let original = Line {
            base: p,
            rows: plan
                .branches
                .iter()
                .map(|b| p.decision(b.node).unwrap())
                .collect(),
            weights: &weights,
        };
        let local = Line {
            base: p,
            rows: self.decisions().iter().collect(),
            weights: &weights,
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let [mut a, mut b] = std::array::from_fn(|_| Fit::new(&plan, [CLASSES; SEATS].into_iter()));
        let Some(fit) = draw(&mut source, o.fit, &pool, stop, |deals| {
            a.add(&plan, &original, deals, stop) && b.add(&plan, &local, deals, stop)
        })?
        else {
            return Ok(None);
        };
        let (Some(first), Some(second)) = (select(&plan, a, stop), select(&plan, b, stop)) else {
            return Ok(None);
        };
        if !first.counts.iter().any(|&n| n > 0) {
            return Err("No fit deals reached this decision. Try more proposals.".into());
        }
        let [mut a, mut b] = std::array::from_fn(|_| Scoring::new(&plan));
        let mut stats: [Accumulator; SEATS] = std::array::from_fn(|_| Accumulator::default());
        let Some(test) = draw(&mut source, o.test, &pool, stop, |deals| {
            let Some(left) = a.compute(&plan, &original, |_, row| first.actions[row], deals, stop)
            else {
                return false;
            };
            let Some(right) = b.compute(&plan, &local, |_, row| second.actions[row], deals, stop)
            else {
                return false;
            };
            for ((deal, x), y) in deals.iter().zip(left).zip(right) {
                let w = deal
                    .combos()
                    .iter()
                    .enumerate()
                    .map(|(i, &combo)| weights.0[i][p.classes[combo as usize] as usize])
                    .product();
                for ((stat, l), r) in stats.iter_mut().zip(x).zip(y) {
                    stat.observe(w, &[l.deviation - l.baseline, r.deviation - r.baseline]);
                }
            }
            true
        })?
        else {
            return Ok(None);
        };
        let total = stats[0].weight();
        if total == 0. {
            return Err("No test deals reached this decision. Try more proposals.".into());
        }
        let rows = stats.map(|s| s.finish(total, 2).conditional.unwrap());
        let effective_samples = rows[0].effective_samples;
        let seats = std::array::from_fn(|i| {
            let row = &rows[i];
            Gains {
                original: row.values[0],
                retrained: row.values[1],
                difference: row.difference(1, 0).unwrap(),
                fitted: [first.counts[i], second.counts[i]],
            }
        });
        Ok((!stop.load(Ordering::Relaxed)).then_some(Challenge {
            seed,
            root: self.root(),
            fit,
            test,
            effective_samples,
            seats,
        }))
    }
}
