//! A single opening-street row at a frozen-policy checkpoint.
use super::{
    Fixed, Layout, Method, Mode, Outcome, Output, Preflight, Progress, Trainer, Trial,
    with_prediction,
};
use chop_solver::{cards::Card, tree::Action};
use std::sync::atomic::AtomicBool;

/// Exact opening-street navigation keys and expected actor (OOP 0, IP 1).
/// Use an empty line for the root. Either private card order is accepted.
#[derive(Clone, Copy, Debug)]
pub struct Selection<'a> {
    pub line: &'a [&'a str],
    pub player: usize,
    pub cards: [Card; 2],
}

/// Net chips from the spot start, including prior commitments. Each loss
/// subtracts this column from the largest EV under the same continuation rule.
#[derive(Clone, Copy, Debug)]
pub struct ContinuationValues {
    /// Both seats use the checkpoint's average strategy after this action.
    pub profile: f32,
    pub profile_loss: f64,
    /// Only the actor optimizes later decisions. Later locks still apply.
    pub best_later: f32,
    pub best_later_loss: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct ContinuationAction {
    /// The amount is the total committed on this street after acting.
    pub action: Action,
    /// Current average play frequency, including any lock.
    pub frequency: f32,
    /// Absent when no compatible opponent reaches the decision. A zero
    /// frequency or zero own reach alone does not remove a price.
    pub values: Option<ContinuationValues>,
}

/// One hand at the last complete checkpoint. The opponent plays the same
/// average strategy in both columns. This unilateral comparison makes no
/// guarantee against an adapting opponent or for a replacement strategy.
#[derive(Debug)]
pub struct Continuation<M = Method> {
    /// Check stop reason, iterations and root gap here before grading.
    pub outcome: Outcome,
    pub method: M,
    pub storage: Mode,
    /// Index in `outcome.layout.tree().decisions()`.
    pub decision: usize,
    pub player: usize,
    /// Physical cards in range order and original parsed weight.
    pub cards: [Card; 2],
    pub weight: f32,
    /// Reaches use each seat's own weights divided by its starting maximum,
    /// multiplied by that seat's preceding average action probabilities.
    pub own_reach: f32,
    /// Sum of normalized opponent reaches excluding both private cards.
    pub compatible_reach: f64,
    /// Probability of this hand AND line given a legal starting deal.
    /// At zero, any available EVs are counterfactual only.
    pub joint_probability: f64,
    /// The current mix is prescribed. Pure-action losses are then diagnostic
    /// only. A single legal column is always forced.
    pub locked: bool,
    /// In exact decision column order, including unplayed actions.
    pub actions: Vec<ContinuationAction>,
}

#[derive(Clone)]
struct Row {
    own: f32,
    compatible: f64,
    joint: f64,
    actions: Vec<ContinuationAction>,
}

pub(super) struct Probe {
    pub node: usize,
    pub player: usize,
    hand: usize,
    width: usize,
    pending: Row,
    completed: Row,
}

struct Resolved {
    decision: usize,
    hand: usize,
    extra: usize,
}

impl Selection<'_> {
    fn resolve(self, layout: &Layout) -> Result<Resolved, String> {
        let decision = layout.tree().decision(self.line)?;
        if decision.player != self.player {
            return Err("selected seat does not act at this decision".into());
        }
        let [a, b] = self.cards;
        if a == b || a >= 52 || b >= 52 {
            return Err("select two distinct cards from the deck".into());
        }
        let hand = layout.ranges()[decision.player]
            .iter()
            .position(|h| h.holds(a) && h.holds(b))
            .ok_or("hand blocked or absent from the acting range")?;
        Ok(Resolved {
            decision: decision.index,
            hand,
            extra: size_of::<Probe>()
                + 2 * decision.choices.len() * size_of::<ContinuationAction>(),
        })
    }
}

impl Preflight {
    /// Validate the selection and quote [Trainer::run_with_continuation]
    /// in logical bytes. Compare with [super::CompactEstimate::limit_bytes].
    pub fn continuation_bytes(
        &self,
        method: impl Into<Method>,
        selection: Selection<'_>,
    ) -> Result<usize, String> {
        self.trial_continuation_bytes(Trial::Regular(method.into()), selection)
    }

    /// Quote [Trainer::run_trial_with_continuation] with the current
    /// storage mode, prediction array if needed, and two rows for the
    /// hand. Reject a delay longer than the available training horizon.
    pub fn trial_continuation_bytes(
        &self,
        trial: Trial,
        selection: Selection<'_>,
    ) -> Result<usize, String> {
        let spot = self.layout.tree().spot();
        trial.check_horizon(spot.max_iterations)?;
        let row = selection.resolve(&self.layout)?;
        let size = self.sizing(spot.threads);
        Ok(with_prediction(size.estimated_bytes, size.cells(), trial).saturating_add(row.extra))
    }
}

impl Trainer {
    /// Like [Self::run] for unraked chips, retaining both continuation
    /// prices for one selection instead of a full street report. Budget
    /// two rows before allocating either or any predictor. A timeout returns
    /// the last complete row if available. Cancellation discards the run.
    /// Uses Compact's f32 policies, reaches and counterfactual values.
    /// Free action paths can round to zero. The root gap is not a
    /// conditional error bound.
    pub fn run_with_continuation(
        self,
        method: impl Into<Method>,
        selection: Selection<'_>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Continuation, String> {
        self.price_hand(method.into(), selection, cancel, notify)
    }

    /// Like [Self::run_with_continuation], including the delayed
    /// [Trial::Wop] average. Warmup counts toward the cap and deadline.
    /// The first WOP-CFR price can be measured only at round 501.
    pub fn run_trial_with_continuation(
        self,
        trial: Trial,
        selection: Selection<'_>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Continuation<Trial>, String> {
        self.price_hand(trial, selection, cancel, notify)
    }

    fn price_hand<M: Copy + Into<Trial>>(
        mut self,
        method: M,
        selection: Selection<'_>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress),
    ) -> Result<Continuation<M>, String> {
        self.clock.check(cancel)?;
        method
            .into()
            .check_horizon(self.layout.tree().spot().max_iterations)?;
        let storage = self.storage_mode();
        let Resolved {
            decision,
            hand,
            extra,
        } = selection.resolve(&self.layout)?;
        let player = selection.player;
        let node = self.layout.starting_nodes()[decision];
        let locked = Fixed::at(&self.layout.locks, node).is_some_and(|l| l.covers(hand));
        let weight = self.initial[player][hand];
        let width = self.initial[player].len();
        let cards = self.layout.ranges()[player][hand].cards;
        self.estimated_bytes = self.estimated_bytes.saturating_add(extra);
        self.prepare_run(method, false, cancel)?;

        let pending = Row {
            own: 0.,
            compatible: 0.,
            joint: 0.,
            actions: self.layout.tree().decisions()[decision]
                .choices
                .iter()
                .map(|c| ContinuationAction {
                    action: c.action,
                    frequency: 1.,
                    values: None,
                })
                .collect(),
        };
        let mut probe = Probe {
            node,
            player,
            hand,
            width,
            completed: pending.clone(),
            pending,
        };
        let outcome = self.run_inner(
            method,
            cancel,
            |p| notify(Progress::unraked(p)),
            Some(Output::Hand(&mut probe)),
        )?;
        let row = probe.completed;
        Ok(Continuation {
            outcome: outcome.unraked(),
            method,
            storage,
            decision,
            player,
            cards,
            weight,
            locked,
            own_reach: row.own,
            compatible_reach: row.compatible,
            joint_probability: row.joint,
            actions: row.actions,
        })
    }
}

impl Probe {
    pub(super) fn commit(&mut self) {
        std::mem::swap(&mut self.completed, &mut self.pending);
    }

    pub(super) fn profile(
        &mut self,
        layout: &Layout,
        mass: f64,
        reach: [&[f32]; 2],
        policy: &[f32],
        values: &[f32],
    ) -> Result<(), &'static str> {
        let hero = self.player;
        let hand = &layout.ranges()[hero][self.hand];
        let row = &mut self.pending;
        // Sum only compatible physical hands. Subtracting blocked mass
        // from the total can erase the whole posterior on a rare line.
        row.own = reach[hero][self.hand];
        row.compatible = layout.ranges()[1 - hero]
            .iter()
            .zip(reach[1 - hero])
            .filter(|(other, _)| !hand.overlaps(other))
            .map(|(_, &w)| f64::from(w))
            .sum();
        row.joint = f64::from(row.own) * row.compatible / mass;
        for (a, action) in row.actions.iter_mut().enumerate() {
            let j = a * self.width + self.hand;
            action.frequency = if policy.is_empty() { 1. } else { policy[j] };
            action.values = if row.compatible > 0. {
                Some(ContinuationValues {
                    profile: conditional(values[j], row.compatible)?,
                    profile_loss: 0.,
                    best_later: 0.,
                    best_later_loss: 0.,
                })
            } else {
                None
            };
        }
        Ok(())
    }

    pub(super) fn best(&mut self, values: &[f32]) -> Result<(), &'static str> {
        let row = &mut self.pending;
        let mut profile = f32::NEG_INFINITY;
        let mut best = f32::NEG_INFINITY;
        for (a, action) in row.actions.iter_mut().enumerate() {
            if let Some(v) = &mut action.values {
                v.best_later = conditional(values[a * self.width + self.hand], row.compatible)?;
                profile = profile.max(v.profile);
                best = best.max(v.best_later);
            }
        }
        for v in row.actions.iter_mut().filter_map(|a| a.values.as_mut()) {
            v.profile_loss = f64::from(profile) - f64::from(v.profile);
            v.best_later_loss = f64::from(best) - f64::from(v.best_later);
        }
        Ok(())
    }
}

fn conditional(value: f32, mass: f64) -> Result<f32, &'static str> {
    let ev = value / mass as f32;
    if !ev.is_finite() || (value != 0. && ev == 0.) {
        return Err("conditional action value outside compact f32 range");
    }
    Ok(ev)
}
