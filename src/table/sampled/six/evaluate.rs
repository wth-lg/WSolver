//! Fit one alternative per seat. Do not train or score on the fit deals.
use super::super::{
    Plan, Sampler,
    evaluate::{BLOCK, Fit, Frozen, Interval, Options, Scoring, Seat, draw},
    plan::{Branch, STACK},
};
use super::{Action, CLASSES, MASKS, Profile, SEATS};
use crate::table::{MAX_SEATS, deals::sample::Sample};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, PartialEq)]
pub struct Evaluation {
    pub seed: u64,
    pub fit: Interval,
    pub test: Interval,
    /// One entry per public decision in [Profile::decisions] order.
    pub responses: Vec<Response>,
    /// Per-seat results in seat order. Changes are on common fresh deals.
    pub seats: [Seat; SEATS],
}

#[derive(Debug, PartialEq)]
pub struct Response {
    pub node: usize,
    pub actor: usize,
    /// One choice per starting class from AA through 22.
    pub classes: Vec<Reply>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reply {
    /// Fit deals in this class with positive reach for every other player.
    pub samples: u32,
    /// With zero observations, keep the original strategy for the test.
    pub action: Option<Action>,
}

impl Frozen for Profile {
    const FIXED_SEATS: Option<usize> = Some(SEATS);
    fn strategy(&self, decision: usize, hand: usize) -> &[f64] {
        self.decisions[decision].classes[hand].strategy()
    }
    fn settlements(
        &self,
        plan: &Plan,
        deal: &Sample,
    ) -> impl Iterator<Item = (usize, [i64; MAX_SEATS])> {
        let showdown = self.opening.showdown(deal.ranks().try_into().unwrap());
        plan.leaves.iter().map(move |&leaf| {
            let mut net = [0; MAX_SEATS];
            net[..SEATS].copy_from_slice(&showdown.net(leaf).unwrap());
            (leaf, net)
        })
    }
}

const LANES: usize = 8;
const LIMIT: u64 = 2_000_000_000;

impl Profile {
    // Count every edge even when the policy assigns it zero probability.
    // Include selection and every lane's hand-by-leaf payoff sums.
    fn evaluation_work(&self, proposals: u64) -> u64 {
        let n = self.tree().node_count();
        let leaves = n - self.decisions.len();
        let rows = self.decisions.len() * CLASSES;
        let hands = CLASSES * SEATS;
        proposals * (2 * n + 16 * SEATS + MASKS) as u64
            + (hands * (n + leaves * LANES) + rows * (LANES + 1)) as u64
    }

    pub(super) fn fit_count(&self, mut fit: u32) -> u32 {
        // Score a quarter as many deals as the fit. The largest permitted
        // tree fits at least 131,072 + 32,768. Preserve whole blocks.
        while self.evaluation_work(u64::from(fit + fit / 4)) > LIMIT {
            fit /= 2;
        }
        fit
    }

    fn evaluation_plan(&self, o: Options) -> Result<Plan<'_>, String> {
        o.validate(self.proposals().end)?;
        let tree = self.tree();
        let n = tree.node_count();
        let leaves = n - self.decisions.len();
        let lanes = LANES;
        let rows = self.decisions.len() * CLASSES;
        let hands = CLASSES * SEATS;
        let work = self.evaluation_work(u64::from(o.fit) + u64::from(o.test));
        if work > LIMIT {
            return Err(format!(
                "{work} compact work units exceed 2000000000. Reduce fit or test deals."
            ));
        }
        // Include outputs, plan, local sampler, stacks, batch results,
        // lane sums and both passes' public scratch. At most 4,832 nodes.
        let bytes = (2 << 20)
            + o.threads * STACK
            + n * 1024
            + rows * size_of::<Reply>()
            + BLOCK * (size_of::<Sample>() + 16 * MAX_SEATS)
            + lanes * (8 * hands * leaves + 4 * rows + 24 * MAX_SEATS * n);
        if bytes > o.max_memory_mb << 20 {
            return Err(format!(
                "Estimated {bytes} bytes exceed the {} MiB evaluation budget.",
                o.max_memory_mb
            ));
        }
        let (branches, leaves) = Branch::layout(tree, leaves, |_| CLASSES, |_| CLASSES);
        // The local index is already a class. Fit and test use the same
        // rows. No second grouping or suit expansion is needed.
        Ok(Plan {
            tree,
            branches,
            leaves,
            local: vec![self.classes.map(usize::from); SEATS],
            classes: None,
            cells: (n - 1) * CLASSES,
            rows,
            lanes,
        })
    }

    /// Choose one alternative strategy per player on the next fit interval,
    /// then switch that player alone against the five frozen opponents on
    /// later test deals. The same options replay the same intervals. Use
    /// fit + test as a skip when reserving independent chart deals.
    ///
    /// Measures a candidate policy, with no equilibrium bound. Differences
    /// in net ticks are signed. Sampling error excludes training and fitting.
    pub fn evaluate(&self, o: Options, cancel: &AtomicBool) -> Result<Option<Evaluation>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let plan = self.evaluation_plan(o)?;
        let seed = self.options.seed;
        let mut source = Sampler::uniform(SEATS, seed, self.proposals().end)?;
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut data = Fit::new(&plan, [CLASSES; SEATS].into_iter());
        let Some(fit) = draw(&mut source, o.fit, &pool, cancel, |deals| {
            data.add(&plan, self, deals, cancel)
        })?
        else {
            return Ok(None);
        };
        let mut responses: Vec<_> = self
            .decisions
            .iter()
            .map(|d| Response {
                node: d.node,
                actor: d.actor,
                classes: vec![Reply::default(); CLASSES],
            })
            .collect();
        let selected = data.select_columns(&plan, cancel, |i, members, best| {
            let h = members[0];
            let samples = data.samples(plan.branches[i].row + h);
            let action = (samples > 0).then_some(self.decisions[i].actions[best]);
            responses[i].classes[h] = Reply { samples, action };
        });
        if selected.is_none() {
            return Ok(None);
        }
        drop(data);
        let mut scoring = Scoring::new(&plan);
        let Some(test) = draw(&mut source, o.test, &pool, cancel, |deals| {
            scoring.add(
                &plan,
                self,
                |i, row| {
                    let a = responses[i].classes[row % CLASSES].action?;
                    Some(
                        self.decisions[i]
                            .actions
                            .iter()
                            .position(|&x| x == a)
                            .unwrap(),
                    )
                },
                deals,
                cancel,
            )
        })?
        else {
            return Ok(None);
        };
        let seats = scoring.finish(test.accepted).try_into().unwrap();
        Ok((!cancel.load(Ordering::Relaxed)).then_some(Evaluation {
            seed,
            fit,
            test,
            responses,
            seats,
        }))
    }
}
