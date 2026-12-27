use super::{Plan, Report, Tree};
use std::hash::{DefaultHasher, Hash, Hasher};

impl Report {
    // In-process identity, never serialized. Actions alone miss antes, odd-chip
    // order and short calls that change terminal payoffs on an identical line.
    pub(in crate::table::sampled) fn identity_for(&self, tree: &Tree) -> u64 {
        let mut tag = DefaultHasher::new();
        (tree.button, tree.ante, tree.seats).hash(&mut tag);
        for s in &tree.states {
            (
                s.bets,
                s.live,
                s.active,
                s.acted,
                s.price,
                s.min_raise,
                s.depth,
                s.actor,
                s.first,
                s.count,
            )
                .hash(&mut tag);
        }
        (
            self.seed,
            &self.ranges,
            &self.proposals,
            self.batch_size,
            self.iterations,
            self.empty_batches,
            self.accepted,
            self.collisions,
        )
            .hash(&mut tag);
        for d in &self.decisions {
            for h in &d.hands {
                (h.combo, h.coverage).hash(&mut tag);
                for p in &h.strategy {
                    p.to_bits().hash(&mut tag);
                }
            }
        }
        tag.finish()
    }

    pub(super) fn validate(&self, plan: &Plan, ranges: &[Vec<(u16, f32)>]) -> Result<(), String> {
        if self.decisions.len() != plan.branches.len() {
            return Err("The profile has a different number of decisions.".into());
        }
        for (d, b) in self.decisions.iter().zip(&plan.branches) {
            let node = plan.tree.node(b.node).unwrap();
            if d.node != b.node
                || d.actor != b.actor
                || d.hands.len() != b.hands
                || d.actions.len() != b.len
                || !node.choices().map(|(a, _)| a).eq(d.actions.iter().copied())
            {
                return Err(format!(
                    "Decision {} does not match the training tree.",
                    b.node
                ));
            }
            for (h, &(id, _)) in d.hands.iter().zip(&ranges[b.actor]) {
                let p = &h.strategy;
                if h.combo != id
                    || p.len() != b.len
                    || p.iter().any(|x| !(0.0..=1.0).contains(x))
                    || (p.iter().sum::<f64>() - 1.).abs() > 1e-12
                {
                    return Err(format!(
                        "Invalid combo or action probabilities at node {}.",
                        b.node
                    ));
                }
            }
        }
        if self.identity != self.identity_for(plan.tree) {
            return Err("Use the original tree and unmodified training report.".into());
        }
        Ok(())
    }
}
