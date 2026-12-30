use super::super::{
    Plan, Sampler,
    chart::{self, Accumulator, Options, Row, Walk},
    evaluate::Interval,
    plan,
};
use super::{Action, CLASSES, Profile, SEATS};
use std::sync::atomic::{AtomicBool, Ordering};

/// Held-out prices under a frozen six-seat strategy. Every forced action
/// uses the same cards. Later moves (including the actor's) use the profile.
#[derive(Debug, PartialEq)]
pub struct Chart {
    pub seed: u64,
    pub interval: Interval,
    pub node: usize,
    pub actor: usize,
    /// The column order for every mix, price and paired comparison.
    pub actions: Vec<Action>,
    /// All starting classes from AA to 22. `trained` counts distinct
    /// suits seen with positive opponent reach. A class shares one policy
    /// across its suits, even if only some combinations were seen.
    pub classes: Vec<Row>,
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
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let start = o.start(self.proposals().end)?;
        let d = self
            .decision(node)
            .ok_or("Choose a six-seat preflop decision.")?;
        let target = self.tree().node(node).unwrap();
        let seed = self.options.seed;
        let mut sampler = Sampler::uniform(SEATS, seed, start)?;
        let plan = Plan::new(self.tree(), sampler.ranges(), plan::Task::Chart(o, node))?;
        let walk = Walk::new(&plan, target);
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
                walk.price(
                    hands[d.actor],
                    |i| {
                        let decision = &self.decisions[i];
                        let row = &decision.classes[hands[decision.actor]];
                        (row.strategy(), row.coverage.counterfactual > 0)
                    },
                    |leaf| showdown.net(leaf.index()).unwrap()[d.actor] as f64,
                )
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
        Ok((!cancel.load(Ordering::Relaxed)).then(|| Chart {
            seed,
            interval,
            node,
            actor: d.actor,
            actions: d.actions.clone(),
            classes,
            total,
        }))
    }
}
