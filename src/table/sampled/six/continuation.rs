//! Train one continuation with the opening strategy held fixed above it.
use super::super::{Sampler, plan::Branch};
use super::{CLASSES, Decision, Options, Profile, SEATS, reach::Reach, walk::Layout};
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrainingDraws {
    /// Draw in proportion to prior actions, rounded up to positive tickets.
    Focused,
    /// Mix in one eighth uniform hands for seats with decisions left.
    /// This gives rare hands more opportunities at some cost to precision.
    Mixed,
}

/// A separate set of decisions below a fixed opening line. This is a
/// local exercise, with no guarantee for the game played from the start.
pub struct Continuation {
    original: Arc<Profile>,
    options: Options,
    draws: TrainingDraws,
    decisions: Vec<Decision>,
    by_node: Vec<usize>,
    accepted: u32,
}

impl Continuation {
    pub fn original(&self) -> &Profile {
        &self.original
    }
    pub fn root(&self) -> usize {
        self.decisions[0].node
    }
    pub fn options(&self) -> Options {
        self.options
    }
    pub fn draws(&self) -> TrainingDraws {
        self.draws
    }
    /// Attempts including collisions. Every accepted deal has six legal
    /// private hands and a common board, including folded cards as blockers.
    pub fn proposals(&self) -> Range<u64> {
        let o = self.options;
        o.start..o.start + u64::from(o.batches) * o.batch_size as u64
    }
    pub fn accepted(&self) -> u32 {
        self.accepted
    }
    /// Decisions trained here, in the original public tree's order.
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }
    /// No result for terminals or decisions outside this continuation.
    pub fn decision(&self, node: usize) -> Option<&Decision> {
        self.decisions.get(*self.by_node.get(node)?)
    }
}

impl Profile {
    // Every child has exactly one parent with a smaller node index.
    pub(super) fn earlier(&self, mut node: usize) -> Vec<(&Decision, usize)> {
        let mut moves = Vec::new();
        for d in self.decisions.iter().rev() {
            if let Some(a) = self
                .tree()
                .node(d.node)
                .unwrap()
                .choices()
                .position(|(_, child)| child.index() == node)
            {
                moves.push((d, a));
                node = d.node;
                if node == 0 {
                    break;
                }
            }
        }
        moves.reverse();
        moves
    }

    /// Restart CFR at a decision after at least one action, using the
    /// original update rule. Earlier play determines the distribution of
    /// hands. All players can adapt from the selected decision onward.
    ///
    /// Use the original seed with a start at or after the end of training.
    /// Reserve any previous evaluation and chart intervals too. Counts
    /// measure accepted deals, without adjusting for unequal weights.
    pub fn train_from(
        self: &Arc<Self>,
        node: usize,
        o: Options,
        draws: TrainingDraws,
        cancel: &AtomicBool,
    ) -> Result<Option<Continuation>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if node == 0 || self.decision(node).is_none() {
            return Err("Pick an open decision after at least one move.".into());
        }
        o.validate()?;
        if o.seed != self.options.seed || o.start < self.proposals().end {
            return Err("Use the opening seed and start after its training deals.".into());
        }
        let tree = self.tree();
        let n = tree.node_count();
        let (branches, _) = Branch::below(
            tree,
            node,
            n - self.decisions.len(),
            |_| CLASSES,
            |_| CLASSES,
        );
        let mut by_node = vec![usize::MAX; n];
        let mut active = [false; SEATS];
        for (i, b) in branches.iter().enumerate() {
            by_node[b.node] = i;
            active[b.actor] = true;
        }

        let mut sampler = Sampler::uniform(SEATS, o.seed, o.start)?;
        let mut ratio = Reach::new(self.earlier(node).into_iter());
        let mut proposal = ratio.clone();
        if draws == TrainingDraws::Mixed {
            for (seat, acts) in active.into_iter().enumerate() {
                if acts {
                    proposal.blend(&self.classes, seat, 0.125);
                }
            }
        }
        let tickets = proposal.tickets(&self.classes, &mut sampler)?;
        // Opponent reach is corrected by the exact proposal tickets.
        // The actor's own ticket is a positive constant within this class,
        // across actions and batches. It scales their entire regret row
        // equally and cancels in regret matching. Own reach in the average
        // starts anew at the selected public decision.
        for (x, q) in ratio.0.iter_mut().flatten().zip(tickets.iter().flatten()) {
            *x /= f64::from(*q);
        }
        let layout = Layout {
            opening: &self.opening,
            branches: &branches,
            by_node: &by_node,
            classes: &self.classes,
            bits: &self.bits,
            initial: Some(&ratio),
        };
        let Some(decisions) = layout.fit(o, self.rule, sampler, cancel)? else {
            return Ok(None);
        };
        let accepted = decisions[0].classes.iter().map(|c| c.coverage.dealt).sum();
        if accepted == 0 {
            return Err("Every deal had overlapping cards. Try more proposals.".into());
        }
        Ok(Some(Continuation {
            original: Arc::clone(self),
            options: o,
            draws,
            decisions,
            by_node,
            accepted,
        }))
    }
}
