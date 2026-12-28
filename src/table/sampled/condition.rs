use super::{Action, Report, Sampler, Tree};
use crate::table::{
    Node,
    deals::streets::{self, Scenario},
};
use chop_solver::equity::COMBOS;
use std::sync::atomic::{AtomicBool, Ordering};

/// Exact conditioning of a fixed preflop strategy on a finite board selection.
#[derive(Debug, PartialEq)]
pub struct Posterior {
    /// Probability of the preflop line given the selected boards and ranges.
    pub line_probability: f64,
    /// Upper bound before removing collisions, including ordered runouts.
    pub candidates: usize,
    /// Compatible scenarios before applying the line.
    pub legal: usize,
    /// Bit i marks a live seat with chips left to bet. All-ins still hold cards.
    pub active_mask: u16,
    /// Retained rows in [streets::exact] order. Probabilities sum to one.
    pub scenarios: Vec<Scenario>,
}

impl Report {
    /// Condition complete deals on a played line in the original preflop tree.
    /// The sampled strategy assumed a check-down after preflop. This prices
    /// that fixed policy, without fitting it to the board or later betting.
    ///
    /// [streets::exact] supplies the prior, including each private and public
    /// weight once. Supply weighted flops or weighted complete boards. Each
    /// legal deal is multiplied by every observed action probability, including
    /// folds. A positive prefix needs counterfactual training support at the
    /// next action. Coverage counts never enter the weights. Zero-probability
    /// actions remove deals. A positive product below normal f64 is an error.
    ///
    /// Use the same line with [crate::table::streets::Tree::after_preflop] and
    /// pass the scenarios to [crate::table::train::streets::Plan::new]. Keep
    /// folded cards hidden. A decision sees only its actor's [Scenario::key].
    ///
    /// Preview with [streets::estimate] on the report ranges. At most
    /// [streets::MAX_SCENARIOS] candidates, one scenario buffer, at most
    /// 81 actions per row and 1–16 ranking workers. Cancellation returns
    /// `Ok(None)` without a partial result.
    ///
    /// ```
    /// use std::sync::atomic::AtomicBool;
    /// use wsolver::table::{Action::*, Game, Tree, sampled};
    /// let game = Game {
    ///     stacks: vec![12, 8, 15], button: 0, small_blind: 1, big_blind: 2, ante: 1,
    ///     raises: vec![], allow_limps: true,
    /// };
    /// let tree = Tree::new(&game, 32)?;
    /// let stop = AtomicBool::new(false);
    /// let options = sampled::Options { batches: 2, threads: 1, ..Default::default() };
    /// let ranges = ["AcAh", "7c2d,KcKs", "9s9c"];
    /// let report = sampled::solve(&tree, &ranges, options, &stop)?.unwrap();
    /// let line = [(0, Call), (1, Fold), (2, Check)];
    /// let boards = [("3c4d5h8sKc", 1.), ("3c4d5h8s9d", 2.)];
    /// let post = report.condition(&tree, &line, &boards, 1, &stop)?.unwrap();
    /// // In this run AA limps 5/6. The small blind folds 72 at 5/6 and KK
    /// // at 1/6. KK blocks Kc, leaving board weights of 3 for 72 and 2 for KK.
    /// assert_eq!(post.scenarios.len(), 3);
    /// assert!((post.line_probability - 17. / 36.).abs() < 1e-14);
    /// # Ok::<(), String>(())
    /// ```
    pub fn condition(
        &self,
        tree: &Tree,
        line: &[(usize, Action)],
        boards: &[(&str, f32)],
        threads: usize,
        cancel: &AtomicBool,
    ) -> Result<Option<Posterior>, String> {
        let cancelled = || cancel.load(Ordering::Relaxed);
        if cancelled() {
            return Ok(None);
        }
        if !(1..=16).contains(&threads) {
            return Err("Use 1–16 workers.".into());
        }
        if self.iterations == 0 || self.accepted == 0 || self.ranges.len() != tree.seats {
            return Err("Conditioning requires observed training deals and the same seats.".into());
        }
        let ranges: Vec<_> = self.ranges.iter().map(String::as_str).collect();
        // Parse exactly the training combo order, without consuming proposals.
        let source = Sampler::new(&ranges, self.seed, 0)?;
        self.validate_profile(tree, source.ranges())?;

        tree.condition_with(
            &ranges,
            line,
            boards,
            threads,
            cancel,
            |node, combo, action| {
                let decision = self.decision(node.index()).expect("validated decision");
                let hand = decision
                    .hands
                    .iter()
                    .find(|hand| hand.combo == combo)
                    .ok_or("Scenario hand missing from the training range.")?;
                if hand.coverage.counterfactual == 0 {
                    return Err(format!(
                        "No training support at node {} for seat {}, combo {combo}.",
                        decision.node, decision.actor
                    ));
                }
                let slot = decision
                    .actions
                    .iter()
                    .position(|&a| a == action)
                    .expect("validated action order");
                Ok(hand.strategy[slot])
            },
        )
    }
}

impl Tree {
    /// Condition a fixed preflop policy on a complete public line and weighted
    /// flops or complete boards. [streets::exact] defines the priors and limits.
    /// Supply one range per seat in table order, including seats that fold.
    ///
    /// For each positive prefix, `policy` receives the current preflop node and
    /// the actor's native combo index once per compatible hand. Return every
    /// (action, probability) in [Node::choices] order, including zeros. Each
    /// probability must be finite in [0, 1]. Rows summing to one within 1e-12
    /// are normalized. An empty row signals missing support.
    ///
    /// Uses 1–16 ranking workers. As in [Report::condition], cancellation
    /// returns `Ok(None)`. A zero-probability line or positive product below
    /// normal f64 returns an error.
    pub fn condition<'a, I>(
        &'a self,
        ranges: &[&str],
        line: &[(usize, Action)],
        boards: &[(&str, f32)],
        threads: usize,
        cancel: &AtomicBool,
        mut policy: impl FnMut(Node<'a>, u16) -> I,
    ) -> Result<Option<Posterior>, String>
    where
        I: IntoIterator<Item = (Action, f64)>,
    {
        self.condition_with(ranges, line, boards, threads, cancel, |node, combo, played| {
            let mut row = policy(node, combo).into_iter();
            let invalid = || format!(
                "Expected a normalized policy in legal action order at node {}, combo {combo}.",
                node.index()
            );
            let mut total = 0.;
            let mut weight = 0.;
            for (action, _) in node.choices() {
                let (supplied, p) = row.next().ok_or_else(invalid)?;
                if supplied != action || !(0.0..=1.0).contains(&p) {
                    return Err(invalid());
                }
                total += p;
                if action == played {
                    weight = p;
                }
            }
            if row.next().is_some() || (total - 1.).abs() > 1e-12 {
                return Err(invalid());
            }
            Ok(weight / total)
        })
    }

    fn condition_with<'a>(
        &'a self,
        ranges: &[&str],
        line: &[(usize, Action)],
        boards: &[(&str, f32)],
        threads: usize,
        cancel: &AtomicBool,
        mut weight: impl FnMut(Node<'a>, u16, Action) -> Result<f64, String>,
    ) -> Result<Option<Posterior>, String> {
        let cancelled = || cancel.load(Ordering::Relaxed);
        if cancelled() {
            return Ok(None);
        }
        if !(1..=16).contains(&threads) {
            return Err("Use 1–16 workers.".into());
        }
        if self.seats != ranges.len() {
            return Err("Supply one range per seat.".into());
        }
        let mut node = self.root();
        let mut path = Vec::new();
        for &(seat, action) in line {
            if node.actor().is_none() {
                return Err("Line continues after preflop betting ended.".into());
            }
            path.push((node, seat, action));
            node = node.play(seat, action)?;
        }
        if node.actor().is_some() {
            return Err("Preflop betting is incomplete.".into());
        }
        let active_mask = node.state().active;
        if active_mask.count_ones() < 2 {
            return Err("The line leaves fewer than two live seats with chips to bet.".into());
        }
        if cancelled() {
            return Ok(None);
        }
        let estimate = streets::estimate(ranges, boards)?;
        // exact checks the candidate cap before allocating its row buffer.
        let Some(mut scenarios) = streets::exact(ranges, boards, threads, cancel)? else {
            return Ok(None);
        };
        let legal = scenarios.len();
        // One weight per visible hand at this decision, shared by all hidden deals.
        let mut weights = vec![None; COMBOS];
        for (node, seat, action) in path {
            weights.fill(None);
            for deal in &mut scenarios {
                if cancelled() {
                    return Ok(None);
                }
                if deal.probability == 0. {
                    continue;
                }
                let combo = deal.combos()[seat];
                let cached = &mut weights[combo as usize];
                let p = match *cached {
                    Some(p) => p,
                    None => {
                        let p = weight(node, combo, action);
                        if cancelled() {
                            return Ok(None);
                        }
                        *cached.insert(p?)
                    }
                };
                deal.probability *= p;
                if p > 0. && !deal.probability.is_normal() {
                    return Err("A positive line weight underflows normal f64.".into());
                }
            }
        }

        let mut total = 0.;
        let mut rounding = 0.;
        for deal in &scenarios {
            let add = deal.probability - rounding;
            let next = total + add;
            rounding = (next - total) - add;
            total = next;
        }
        if total == 0. {
            return Err("The line has zero probability on these boards.".into());
        }
        scenarios.retain(|deal| deal.probability > 0.);
        for deal in &mut scenarios {
            deal.probability /= total;
        }
        if cancelled() {
            return Ok(None);
        }
        Ok(Some(Posterior {
            line_probability: total,
            candidates: estimate.candidates as usize,
            legal,
            active_mask,
            scenarios,
        }))
    }
}
