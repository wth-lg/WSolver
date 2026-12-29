use super::{Plan, Report, Tree};
use std::hash::{DefaultHasher, Hash, Hasher};

impl Report {
    // In-process identity, never serialized. Identical actions can leave
    // different stacks behind or change payouts through antes and odd-chip order.
    pub(in crate::table::sampled) fn identity_for(&self, tree: &Tree) -> u64 {
        let mut tag = DefaultHasher::new();
        (tree.button, tree.ante, &tree.stacks).hash(&mut tag);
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
            self.dealing,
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
                (h.combo, h.coverage, h.policy_trained).hash(&mut tag);
                for p in &h.strategy {
                    p.to_bits().hash(&mut tag);
                }
            }
        }
        tag.finish()
    }

    pub(super) fn validate(&self, plan: &Plan, ranges: &[Vec<(u16, f32)>]) -> Result<(), String> {
        self.validate_profile(plan.tree, ranges)
    }

    // Conditioning needs the same checks without allocating a training plan.
    pub(in crate::table::sampled) fn validate_profile(
        &self,
        tree: &Tree,
        ranges: &[Vec<(u16, f32)>],
    ) -> Result<(), String> {
        let mismatch = "The profile has a different number of decisions.";
        let mut decisions = self.decisions.iter();
        for i in 0..tree.node_count() {
            let node = tree.node(i).unwrap();
            let Some(actor) = node.actor() else { continue };
            let d = decisions.next().ok_or(mismatch)?;
            let len = node.choices().len();
            if d.node != i
                || d.actor != actor
                || d.hands.len() != ranges[actor].len()
                || d.actions.len() != len
                || !node.choices().map(|(a, _)| a).eq(d.actions.iter().copied())
            {
                return Err(format!("Decision {} does not match the training tree.", i));
            }
            for (h, &(id, _)) in d.hands.iter().zip(&ranges[actor]) {
                let p = &h.strategy;
                if h.combo != id
                    || p.len() != len
                    || p.iter().any(|x| !(0.0..=1.0).contains(x))
                    || (p.iter().sum::<f64>() - 1.).abs() > 1e-12
                {
                    return Err(format!(
                        "Invalid combo or action probabilities at node {}.",
                        i
                    ));
                }
            }
        }
        if decisions.next().is_some() {
            return Err(mismatch.into());
        }
        if self.identity != self.identity_for(tree) {
            return Err("Use the original tree and unmodified training report.".into());
        }
        Ok(())
    }
}
