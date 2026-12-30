//! Review a two-choice decision with the actor's hand held fixed.
//! Both samples use the same public information and frozen policy.
//! The grades are teaching thresholds, never an equilibrium bound.

use super::{Action, Prices, Study};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PriceSource {
    /// Draw at the start of the street and reweight at the decision.
    Street,
    /// Draw from the line leading up to the decision.
    Line,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Grade {
    Ahead,
    Behind,
    Close,
    SparseTraining,
    MissingPrice,
    Fallback,
    SparseSample,
}

/// One held-out comparison, in the same ticks as the public game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    pub chosen: f64,
    pub other: f64,
    /// Chosen minus alternative on the same set of deals.
    pub gap: f64,
    pub standard_error: Option<f64>,
    pub effective: f64,
    pub fallback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assessment {
    pub actor: usize,
    /// The pot and call amount immediately before the choice, in ticks.
    pub pot: u32,
    pub cost: u32,
    pub chosen: Action,
    pub other: Action,
    /// None when the policy itself needed a fallback.
    pub frequency: Option<f64>,
    pub training: u32,
    pub sets: [Option<Comparison>; 2],
}

impl Study {
    /// Price a learner's choice against a single alternative. Repeated
    /// requests for the same hand and source reuse the same deal intervals.
    pub fn assess(
        &self,
        node: usize,
        combo: u16,
        chosen: Action,
        source: PriceSource,
        stop: &AtomicBool,
    ) -> Result<Option<Assessment>, String> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let d = self.decision(node).ok_or("Choose an active decision.")?;
        if d.actions.len() != 2 {
            return Err("Review needs a decision with two choices.".into());
        }
        let i = d
            .actions
            .iter()
            .position(|&a| a == chosen)
            .ok_or("Choose an available move.")?;
        let row = self
            .hand(node, combo)
            .ok_or("Choose a hand available on this board.")?;
        let here = self.plan().tree().node(node).unwrap();
        let training = row.coverage.counterfactual;
        let checks = match source {
            PriceSource::Street => self.price_twice(node, combo, stop),
            PriceSource::Line => self.line_price_twice(node, combo, stop),
        }?;
        Ok(checks.map(|p| Assessment {
            actor: d.actor,
            pot: here.committed().iter().sum(),
            cost: here.bets().iter().copied().max().unwrap() - here.bets()[d.actor],
            chosen,
            other: d.actions[1 - i],
            frequency: (training > 0).then(|| row.strategy()[i]),
            training,
            sets: p.map(|p| Comparison::read(p, i)),
        }))
    }
}

impl Comparison {
    fn read(p: Prices, i: usize) -> Option<Self> {
        let v = p.total.conditional?;
        let gap = v.difference(i, 1 - i)?;
        Some(Self {
            chosen: v.values[i].ticks,
            other: v.values[1 - i].ticks,
            gap: gap.ticks,
            standard_error: gap.standard_error,
            effective: v.effective_samples,
            fallback: v.prefix_fallback > 0 || v.actor_fallback > 0 || v.suffix_fallback > 0,
        })
    }
}

impl Assessment {
    pub fn grade(&self) -> Grade {
        if self.training < 100 {
            return Grade::SparseTraining;
        }
        let [Some(a), Some(b)] = self.sets else {
            return Grade::MissingPrice;
        };
        if a.fallback || b.fallback {
            return Grade::Fallback;
        }
        let [Some(sa), Some(sb)] = [a.standard_error, b.standard_error] else {
            return Grade::SparseSample;
        };
        if a.effective < 200. || b.effective < 200. {
            return Grade::SparseSample;
        }
        if a.gap > 2. * sa && b.gap > 2. * sb {
            Grade::Ahead
        } else if a.gap < -2. * sa && b.gap < -2. * sb {
            Grade::Behind
        } else {
            Grade::Close
        }
    }

    /// Estimated cost against the alternative for a graded choice only.
    /// Average the two gaps. Report zero if the learner's move is ahead.
    pub fn loss_ticks(&self) -> Option<f64> {
        match self.grade() {
            Grade::Ahead => Some(0.),
            Grade::Behind => Some(-0.5 * (self.sets[0]?.gap + self.sets[1]?.gap)),
            _ => None,
        }
    }

    pub fn loss_percent_of_pot(&self) -> Option<f64> {
        if self.pot == 0 {
            return None;
        }
        Some(100. * self.loss_ticks()? / f64::from(self.pot))
    }
}
