//! Compare one change of action, keeping everybody's later average
//! strategy fixed. The same private hands and board back all choices.
mod check;
pub use check::Challenge;
mod practice;
pub use practice::{Review, Signal, TestedHand};
mod chart;
pub use chart::{Chart, ClassPrice};
mod estimate;
pub use estimate::{Estimate, Values};

use super::{ACTIONS, Action, CLASSES, Decision, Direct, Position, Profile, Reach, action_seed};
use crate::{
    play::Random,
    table::{MAX_SEATS, heads_up::class_index},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Payoff {
    /// Whole-hand net ticks relative to the starting stack.
    pub net: i64,
    /// At least one later decision used an unobserved row.
    pub fallback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scenario {
    pub weight: f64,
    pay: [Payoff; ACTIONS],
    len: u8,
}
impl Scenario {
    /// Same order as the actions in [Pricing::decision].
    pub fn payoffs(&self) -> &[Payoff] {
        &self.pay[..self.len as usize]
    }
}

/// An immutable decision for out-of-sample analysis. Prices are
/// conditional on earlier play and one fixed menu of legal actions.
pub struct Pricing<'a> {
    profile: &'a Profile,
    pos: Position<'a>,
    hands: Direct,
    reach: Reach,
    decision: Decision,
    mass: Vec<[f64; CLASSES]>,
}

impl Profile {
    /// The line starts after any fixed actions in this profile.
    pub fn pricing(&self, line: &[Action]) -> Result<Pricing<'_>, &'static str> {
        let reach = self.reach(line)?;
        let hands = reach.direct()?;
        let decision = self.decision(line)?;
        let mut pos = self.start();
        let mut mass =
            vec![[self.options.rule.mass(self.options.batches); CLASSES]; self.game.stacks.len()];
        for &a in line {
            let s = pos.actor().unwrap();
            let k = pos.choices().position(|(x, _)| x == a).unwrap();
            let n = pos.choices().count();
            for (h, clock) in mass[s].iter_mut().enumerate() {
                *clock = self.book.average(pos.history(), h as u8, n, *clock).total[k];
            }
            pos = pos.play(s, a)?;
        }
        Ok(Pricing {
            profile: self,
            pos,
            hands,
            reach,
            decision,
            mass,
        })
    }
}

impl Pricing<'_> {
    pub fn decision(&self) -> &Decision {
        &self.decision
    }
    pub fn reach(&self) -> &Reach {
        &self.reach
    }

    /// Use a unique fresh proposal per scenario. Each action has the
    /// same board, opponents and stream of random decisions. Represent
    /// missing future rows with equal weights and flag that use.
    pub fn sample(&self, combo: u16, proposal: u64) -> Result<Scenario, &'static str> {
        if !(self.profile.next()..1 << 31).contains(&proposal) {
            return Err("Price actions on fresh proposals after training, before 2^31.");
        }
        let hero = self.decision.actor;
        let seed = self.profile.options.seed;
        let a = self.hands.given(seed, proposal, hero, combo)?;
        self.play(a, proposal)
    }

    fn play(&self, a: super::Assignment, proposal: u64) -> Result<Scenario, &'static str> {
        let hero = self.decision.actor;
        let seed = self.profile.options.seed;
        let mut classes = [0; MAX_SEATS];
        let mut initial = [0.; MAX_SEATS];
        for (s, &id) in a.deal.combos().iter().enumerate() {
            let h = class_index(id as usize).unwrap();
            classes[s] = h as u8;
            initial[s] = self.mass[s][h];
        }
        let first = self.profile.book.average(
            self.pos.history(),
            classes[hero],
            self.decision.actions.len(),
            initial[hero],
        );
        let mut pay = [Payoff::default(); ACTIONS];
        for (j, (_, mut pos)) in self.pos.choices().enumerate() {
            let mut clock = initial;
            clock[hero] = first.total[j];
            let mut rng = Random(action_seed(seed, proposal, hero));
            let mut fallback = false;
            let net = loop {
                if pos.live_mask() & (1 << hero) == 0 {
                    break -i64::from(pos.bets()[hero] + self.profile.game.ante);
                }
                let Some(s) = pos.actor() else {
                    break pos.net(hero, a.deal.ranks())?;
                };
                let n = pos.choices().count();
                let row = self
                    .profile
                    .book
                    .average(pos.history(), classes[s], n, clock[s]);
                fallback |= row.visits == 0;
                let k = rng.pick(row.total[..n].iter().copied())?;
                clock[s] = row.total[k];
                pos = pos.choices().nth(k).unwrap().1;
            };
            pay[j] = Payoff { net, fallback };
        }
        Ok(Scenario {
            weight: a.weight,
            pay,
            len: self.decision.actions.len() as u8,
        })
    }
}
