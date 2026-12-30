mod focus;
use super::super::{
    Plan, Sampler,
    chart::{self, Accumulator, Options, Row, Walk},
    evaluate::Interval,
    plan,
};
use super::{Action, CLASSES, Continuation, Profile, SEATS};
use focus::Focus;
use std::sync::atomic::{AtomicBool, Ordering};

/// How the chart obtained private hands. Neither method changes training.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sampling {
    /// Uniform legal deals, weighted by the actions before this decision.
    Uniform,
    /// Likely combinations for the selected line. Weights correct for
    /// the different proposal, including removal of folded cards.
    Focused,
    /// As focused, but for a repeat decision mix the acting player's
    /// earlier reach with uniform hands before collision rejection.
    /// This improves coverage of unlikely classes at some cost to the
    /// effective sample size of the whole range.
    Balanced,
}

impl Continuation {
    /// Compare actions at a decision in this continuation. Earlier players
    /// follow the original strategy up to the root and the local strategy
    /// thereafter. Prices start after both training runs, plus [Options::skip].
    pub fn chart_with(
        &self,
        node: usize,
        o: Options,
        sampling: Sampling,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, String> {
        self.original().quote(Some(self), node, o, sampling, cancel)
    }
}

/// Held-out prices under a frozen six-seat strategy. Every forced action
/// uses the same cards. Later moves (including the actor's) use the profile.
#[derive(Debug, PartialEq)]
pub struct Chart {
    pub seed: u64,
    pub interval: Interval,
    pub sampling: Sampling,
    /// Estimated probability of seeing this line from the root, including
    /// all earlier folds. Absent without accepted deals. Sampling noise can
    /// put this estimate above one. Use this field for both sampling modes.
    pub line_probability: Option<f64>,
    pub node: usize,
    pub actor: usize,
    /// The column order for every mix, price and paired comparison.
    pub actions: Vec<Action>,
    /// All starting classes from AA to 22. `trained` counts distinct
    /// suits seen with positive opponent reach. A class shares one policy
    /// across its suits, even if only some combinations were seen.
    pub classes: Vec<Row>,
    /// With focused sampling, weight is a sum of proposal corrections.
    /// Dividing it by the accepted count does not estimate line probability.
    pub total: Row,
}

impl Profile {
    /// Draw after training, optionally reserving an interval with
    /// [Options::skip]. Call with the same options for every decision to
    /// replay the same held-out deals. Prices are net ticks from before
    /// posting. Low effective counts and untrained moves limit their use.
    pub fn chart(
        &self,
        node: usize,
        o: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, String> {
        self.chart_with(node, o, Sampling::Uniform, cancel)
    }

    /// As [Self::chart], with an optional importance sampler for rare lines.
    /// Focused draws use every seat's earlier play, reject any collision,
    /// and correct each price back to the original conditional distribution.
    /// Counts reflect accepted proposals. Use [Chart::line_probability] for
    /// line frequency. Reusing offsets across modes does not pair the deals.
    pub fn chart_with(
        &self,
        node: usize,
        o: Options,
        sampling: Sampling,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, String> {
        self.quote(None, node, o, sampling, cancel)
    }

    fn quote(
        &self,
        local: Option<&Continuation>,
        node: usize,
        o: Options,
        sampling: Sampling,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let after = local.map_or_else(|| self.proposals().end, |c| c.proposals().end);
        let start = o.start(after)?;
        let d = match local {
            Some(c) => c
                .decision(node)
                .ok_or("Choose a decision inside this continuation.")?,
            None => self
                .decision(node)
                .ok_or("Choose a six-seat preflop decision.")?,
        };
        // Map the public plan once. Only the prefix above the local root
        // can use an original decision when pricing a continuation.
        let table: Vec<_> = self
            .decisions
            .iter()
            .map(|d| local.and_then(|c| c.decision(d.node)).unwrap_or(d))
            .collect();
        let target = self.tree().node(node).unwrap();
        let seed = self.options.seed;
        let mut sampler = Sampler::uniform(SEATS, seed, start)?;
        let plan = Plan::new(
            self.tree(),
            sampler.ranges(),
            plan::Task::LookupChart(o, node),
        )?;
        let walk = Walk::new(&plan, target);
        let focus = match sampling {
            Sampling::Uniform => None,
            Sampling::Focused | Sampling::Balanced => {
                let actor = (sampling == Sampling::Balanced).then_some(d.actor);
                let prefix = walk.prefix.iter().map(|&(i, a)| (table[i], a));
                Some(Focus::new(&self.classes, prefix, &mut sampler, actor)?)
            }
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(plan::STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut counts = [0; CLASSES];
        for h in self.classes {
            counts[h as usize] += 1;
        }
        let mut all = Accumulator::default();
        let mut rows = Vec::with_capacity(CLASSES);
        for (class, n) in d.classes.iter().zip(counts) {
            let mut row = Accumulator::default();
            row.include(class.coverage, n);
            all.include(class.coverage, n);
            rows.push(row);
        }
        let interval = chart::measure(
            &mut sampler,
            o.proposals,
            &pool,
            cancel,
            |deal| {
                let hands: [usize; SEATS] =
                    std::array::from_fn(|i| self.classes[deal.combos()[i] as usize] as usize);
                let showdown = self.opening.showdown(deal.ranks().try_into().unwrap());
                let mut out = walk.price(
                    hands[d.actor],
                    |i| {
                        let decision = table[i];
                        let row = &decision.classes[hands[decision.actor]];
                        (row.strategy(), row.coverage.counterfactual > 0)
                    },
                    |leaf| showdown.net(leaf.index()).unwrap()[d.actor] as f64,
                )?;
                if let Some(f) = &focus {
                    out.weight = f.correct(hands, out.weight);
                }
                Some(out)
            },
            |out| {
                let class = &d.classes[out.hand];
                let fallback = class.coverage.counterfactual == 0;
                rows[out.hand].record(class.strategy(), fallback, out);
                all.record(class.strategy(), fallback, out);
            },
        )?;
        let Some(interval) = interval else {
            return Ok(None);
        };
        let total_weight = all.weight();
        let mut total = all.finish(total_weight, d.actions.len());
        total.trained = 0;
        let classes = rows
            .into_iter()
            .zip(&d.classes)
            .map(|(stats, c)| {
                let mut row = stats.finish(total_weight, d.actions.len());
                row.trained = c.trained_combos();
                total.trained += row.trained;
                row
            })
            .collect();
        let line_probability = (interval.accepted > 0).then(|| {
            if walk.prefix.is_empty() {
                1.
            } else {
                total_weight * focus.as_ref().map_or(1., |f| f.scale) / f64::from(o.proposals)
            }
        });
        Ok((!cancel.load(Ordering::Relaxed)).then(|| Chart {
            seed,
            sampling,
            line_probability,
            interval,
            node,
            actor: d.actor,
            actions: d.actions.clone(),
            classes,
            total,
        }))
    }
}
