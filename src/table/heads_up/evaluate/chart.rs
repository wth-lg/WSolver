use super::{Branch, CLASSES, Policy, Prepared, Vector, storage};
use crate::table::{Action, MAX_SIZES};
use std::sync::atomic::{AtomicBool, Ordering};

/// One public prefix, including all previous actions and excluding the next choice.
#[derive(Debug, PartialEq)]
pub struct Reach {
    pub node: usize,
    /// Unconditional probability of this prefix over legal private deals.
    pub probability: f64,
    /// Each seat's own action likelihood by class. These factors exclude
    /// private card priors, the opponent's actions and card removal.
    pub factors: [[f64; CLASSES]; 2],
}

/// One decision under a frozen heads-up checkdown policy.
#[derive(Debug, PartialEq)]
pub struct Chart {
    pub node: usize,
    pub actor: usize,
    /// Legal order for both the range mix and every [ReachedClass::choices] slice.
    pub actions: Vec<Action>,
    /// Unconditional probability of reaching this decision.
    pub probability: f64,
    /// Action probabilities given this line, or None if the line is unreachable.
    pub mix: Option<Vec<f64>>,
    /// All [CLASSES] in chart order. None means no joint support for this
    /// class on the line. [Policy::row] still exposes the raw strategy there.
    pub classes: Vec<Option<ReachedClass>>,
}

#[derive(Debug, PartialEq)]
pub struct ReachedClass {
    /// Joint probability of this acting class and the public line.
    pub mass: f64,
    /// Probability of this class given the line.
    pub share: f64,
    // Inline storage for fold, check/call, configured sizes and a shove.
    values: [ActionValue; MAX_SIZES + 3],
    len: usize,
}

impl ReachedClass {
    /// Includes legal actions assigned zero probability by this class.
    pub fn choices(&self) -> &[ActionValue] {
        &self.values[..self.len]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionValue {
    /// Frozen action probability given the class and line.
    pub probability: f64,
    /// Net ticks from before posting if the actor takes this action now
    /// and both players follow the frozen policy thereafter.
    pub ev: f64,
}

impl Prepared<'_> {
    // Per actor class, count legal pairs weighted only by the other seat's
    // actions. This is also the denominator for the child's actor EV.
    fn weights(&self, index: usize, actor: usize) -> (Vector, f64) {
        let reach = &self.frames[index].reach;
        let compatible: Vector = std::array::from_fn(|i| {
            self.chance.pairs[i]
                .iter()
                .zip(&reach[1 - actor])
                .map(|(n, p)| n * p)
                .sum()
        });
        let total = compatible
            .iter()
            .zip(&reach[actor])
            .map(|(n, p)| n * p)
            .sum();
        (compatible, total)
    }

    /// Read a decision or terminal by node index. At a passive showdown
    /// exit the factors are still preflop. For a fixed flop, assign each
    /// combo its seat's factor via [class_index](crate::table::heads_up::class_index)
    /// and apply board and pair blockers once. Cancellation returns `Ok(None)`.
    pub fn reach(
        &mut self,
        policy: &Policy<'_>,
        index: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Reach>, &'static str> {
        self.check_policy(policy)?;
        let node = self.tree.node(index).ok_or("invalid preflop node index")?;
        // Tree appends children in decision order. Stop after reaching the
        // requested node without computing any showdown values.
        for b in &self.branches {
            if b.first > index {
                break;
            }
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            b.forward(&mut self.frames, policy);
        }
        let (_, total) = self.weights(index, node.actor().unwrap_or(0));
        Ok((!cancel.load(Ordering::Relaxed)).then(|| Reach {
            node: index,
            probability: total / self.chance.deals,
            factors: self.frames[index].reach,
        }))
    }

    /// Price one decision by node index. Pass the returned [average](super::Report::policy)
    /// for a trained solution. An unreachable decision has no mix or
    /// supported classes. Cancellation returns `Ok(None)`.
    pub fn chart(
        &mut self,
        policy: &Policy<'_>,
        index: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Chart>, &'static str> {
        let node = self.tree.node(index).ok_or("invalid preflop node index")?;
        let b = Branch::new(node).ok_or("expected a preflop decision")?;
        if self.evaluate(policy, cancel)?.is_none() {
            return Ok(None);
        }
        let actor = b.actor;
        let (compatible, total) = self.weights(index, actor);
        let mut actions = storage(b.width)?;
        actions.extend(node.choices().map(|(action, _)| action));
        let mut mix = storage(b.width)?;
        mix.resize(b.width, 0.);
        let mut classes = storage(CLASSES)?;
        let children = &self.frames[b.first..b.first + b.width];
        for (i, row) in b.rows(policy).enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let weight = compatible[i] * self.frames[index].reach[actor][i];
            if weight == 0. {
                classes.push(None);
                continue;
            }
            let mut class = ReachedClass {
                mass: weight / self.chance.deals,
                share: weight / total,
                values: [ActionValue {
                    probability: 0.,
                    ev: 0.,
                }; MAX_SIZES + 3],
                len: b.width,
            };
            for (j, &probability) in row.iter().enumerate() {
                mix[j] += weight * probability;
                // Child EV already integrates hidden opponents and later
                // actions. It excludes the actor's own reach, even here.
                class.values[j] = ActionValue {
                    probability,
                    ev: children[j].ev[actor][i] / compatible[i],
                };
            }
            classes.push(Some(class));
        }
        let mix = (total > 0.).then(|| {
            for p in &mut mix {
                *p /= total;
            }
            mix
        });
        Ok(Some(Chart {
            node: index,
            actor,
            actions,
            probability: total / self.chance.deals,
            mix,
            classes,
        }))
    }
}
