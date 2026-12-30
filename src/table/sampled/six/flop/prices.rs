//! Force each legal move once on each held-out deal. All later actions
//! follow the frozen study. Prices include chips already in the pot.
use super::super::{Action, CLASSES, COMBOS, Sampling, Showdown};
use super::{Deal, Decision, Study};
use crate::table::{
    heads_up::class_index,
    sampled::{
        chart::{Accumulator, Options, Outcome, Row},
        evaluate::Interval,
        plan::STACK,
    },
    streets::Node,
};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// One public decision, optionally given the acting seat's two cards.
/// Row weights are relative and include the prior sampling correction.
/// Only compare shares *within* this result.
#[derive(Debug, PartialEq)]
pub struct Prices {
    pub node: usize,
    pub actor: usize,
    pub known: Option<u16>,
    pub actions: Vec<Action>,
    pub seed: u64,
    pub interval: Interval,
    pub total: Row,
    pub classes: Vec<Row>,
    combos: Vec<Row>,
}

impl Prices {
    /// None for blocked cards, a different pinned hand or no preflop support.
    /// A legal hand with no fresh estimate has an empty conditional.
    pub fn hand(&self, id: u16) -> Option<&Row> {
        self.combos.get(id as usize).filter(|r| r.combos != 0)
    }
}

impl Study {
    pub(super) fn path(&self, mut node: usize) -> Vec<(&Decision, usize)> {
        let mut path = Vec::new();
        for d in self.decisions().iter().rev() {
            if node == 0 {
                break;
            }
            let n = self.plan().tree().node(d.node).unwrap();
            let first = n.choices().next().unwrap().1.index();
            if (first..first + d.actions.len()).contains(&node) {
                path.push((d, node - first));
                node = d.node;
            }
        }
        path.reverse();
        path
    }

    fn value(
        &self,
        n: Node<'_>,
        a: usize,
        d: &Deal,
        show: &Showdown<'_>,
        fallback: &mut bool,
    ) -> f64 {
        let Some(decision) = self.decision(n.index()) else {
            return show.net(n.index()).unwrap()[a] as f64;
        };
        let row = &decision.hands[d.hands[decision.actor] as usize];
        *fallback |= row.coverage.counterfactual == 0;
        n.choices()
            .zip(row.strategy())
            .filter(|(_, p)| **p > 0.)
            .map(|((_, child), &p)| p * self.value(child, a, d, show, fallback))
            .sum()
    }

    fn price(
        &self,
        node: Node<'_>,
        actor: usize,
        path: &[(&Decision, usize)],
        deal: &Deal,
    ) -> Outcome {
        let mut out = Outcome {
            hand: deal.hands[actor] as usize,
            weight: deal.weight,
            prefix: deal.fallback != 0,
            ..Default::default()
        };
        for &(d, i) in path {
            let row = &d.hands[deal.hands[d.actor] as usize];
            out.prefix |= row.coverage.counterfactual == 0;
            out.weight *= row.strategy()[i];
        }
        if out.weight > 0. {
            let show = self.plan().showdown(deal.ranks);
            for (value, (_, child)) in out.ticks.iter_mut().zip(node.choices()) {
                *value = self.value(child, actor, deal, &show, &mut out.suffix);
            }
        }
        out
    }

    /// Reserve fresh proposals after training plus the requested skip.
    /// Repeating identical inputs reproduces the same sample. For a second
    /// price check, advance skip by at least the first proposal count.
    pub fn prices(
        &self,
        node: usize,
        known: Option<u16>,
        o: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Prices>, String> {
        self.estimate_prices(node, known, o, cancel, false)
    }

    /// Price a decision with proposals conditioned on all earlier public
    /// actions. This can help when very few deals reach a late decision.
    /// Do not compare unnormalized weights across the two estimators.
    /// Reserve a separate skip when comparing with [Self::prices].
    pub fn line_prices(
        &self,
        node: usize,
        known: Option<u16>,
        o: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Prices>, String> {
        self.estimate_prices(node, known, o, cancel, true)
    }

    fn estimate_prices(
        &self,
        node: usize,
        known: Option<u16>,
        o: Options,
        cancel: &AtomicBool,
        focus: bool,
    ) -> Result<Option<Prices>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let d = self.decision(node).ok_or("Choose a flop decision.")?;
        let target = self.plan().tree().node(node).unwrap();
        let actor = d.actor;
        let train = self.options();
        let start = o.start(train.start + u64::from(train.batches) * train.batch_size as u64)?;
        let attempts = u64::from(o.proposals);
        self.plan().fresh(train.seed, start, attempts)?;
        const BLOCK: usize = 8192;
        let extra = if focus {
            super::SEATS * COMBOS * size_of::<Option<super::Prior>>()
        } else {
            0
        };
        let stats = if known.is_some() {
            1
        } else {
            COMBOS + CLASSES + 1
        };
        let bytes = extra
            + (4 << 20)
            + o.threads * STACK
            + BLOCK * (size_of::<Deal>() + size_of::<Outcome>())
            + stats * size_of::<Accumulator>()
            + (COMBOS + CLASSES + 1) * 1024;
        if bytes > o.max_memory_mb << 20 {
            return Err("Increase the memory limit for flop prices.".into());
        }
        let mut path = self.path(node);
        let work = attempts * (192 + 2 * self.plan().tree().node_count() as u64)
            + if focus {
                (COMBOS * (path.len() + super::SEATS)) as u64
            } else {
                0
            };
        if work > 2_000_000_000 {
            return Err("Reduce the number of flop pricing deals.".into());
        }
        let f = self.plan().start();
        let pinned = known.map(|id| (actor, id));
        let mut chance = if focus && !path.is_empty() {
            let chance = f.given_line(train.seed, start, pinned, &path)?;
            // The corrected tickets already include every prefix move.
            path.clear();
            chance
        } else {
            f.chance(train.seed, start, Sampling::Focused, pinned)?
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(o.threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let mut total = Accumulator::default();
        // With a pinned pair the combo, class and entire sample coincide.
        // Keep just one set of paired moments until the report is ready.
        let mut grid = if let Some(id) = known {
            let row = self
                .hand(node, id)
                .ok_or("No trained range for this hand.")?;
            total.include(row.coverage, 1);
            None
        } else {
            let blank = |n| (0..n).map(|_| Accumulator::default()).collect::<Vec<_>>();
            let mut combos = blank(COMBOS);
            let mut classes = blank(CLASSES);
            for (h, row) in combos.iter_mut().enumerate() {
                if let Some(r) = self.hand(node, h as u16) {
                    row.include(r.coverage, 1);
                    classes[class_index(h).unwrap()].include(r.coverage, 1);
                    total.include(r.coverage, 1);
                }
            }
            Some((combos, classes))
        };
        let mut accepted = 0;
        let mut values = Vec::with_capacity(BLOCK);
        while chance.position() < start + attempts {
            let count = BLOCK.min((start + attempts - chance.position()) as usize);
            let Some(deals) =
                chance.for_payouts(count, &pool, cancel, self.plan().start().live_mask())?
            else {
                return Ok(None);
            };
            accepted += deals.len() as u32;
            pool.install(|| {
                deals
                    .par_iter()
                    .map(|deal| self.price(target, actor, &path, deal))
                    .collect_into_vec(&mut values)
            });
            for v in &values {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                if v.weight > 0. && !(v.weight * v.weight).is_normal() {
                    return Err("This line has too little reach to price reliably.".into());
                }
                let h = v.hand;
                let c = &d.hands[h];
                let missing = c.coverage.counterfactual == 0;
                if let Some((combos, classes)) = &mut grid {
                    combos[h].record(c.strategy(), missing, v);
                    classes[class_index(h).unwrap()].record(c.strategy(), missing, v);
                }
                total.record(c.strategy(), missing, v);
            }
        }
        let mass = total.weight();
        let finish = |a: Accumulator| a.finish(mass, d.actions.len());
        let interval = Interval {
            proposals: start..start + attempts,
            accepted,
        };
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let total = finish(total);
        let (combos, classes) = if let Some((combos, classes)) = grid {
            (
                combos.into_iter().map(finish).collect(),
                classes.into_iter().map(finish).collect(),
            )
        } else {
            let id = known.unwrap() as usize;
            let mut combos = vec![Row::default(); COMBOS];
            let mut classes = vec![Row::default(); CLASSES];
            combos[id] = total.clone();
            classes[class_index(id).unwrap()] = total.clone();
            (combos, classes)
        };
        Ok(Some(Prices {
            node,
            actor,
            known,
            seed: train.seed,
            interval,
            actions: d.actions.clone(),
            total,
            combos,
            classes,
        }))
    }
}
