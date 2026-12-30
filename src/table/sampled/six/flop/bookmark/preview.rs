use super::{
    super::{Plan, plan::MAX_NODES},
    Action, Bookmark, Menu, Options, Round, Rule, Sampling,
};
use crate::table::streets::{Postflop, Street, Tree};

/// Public information at a two-action desktop exercise. Half-blind ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrillSpot {
    pub actor: usize,
    pub pot: u32,
    pub cost: u32,
    pub bet: u32,
    pub rule: Rule,
    pub actions: [Action; 2],
}

impl Round {
    fn check_defaults(&self, expected: Options) -> Result<(), &'static str> {
        if (self.batches, self.batch_size, self.seed, self.start)
            != (
                expected.batches,
                expected.batch_size,
                expected.seed,
                expected.start,
            )
        {
            return Err("This drill uses a different training schedule.");
        }
        Ok(())
    }
}

impl Bookmark {
    /// Replay public actions only. Require the two-choice lesson settings.
    /// Training and private reach checks happen when opening the drill.
    pub fn drill_spot(&self) -> Result<DrillSpot, String> {
        self.check_shape()?;
        let (game, opts) = self.preflop.opening()?;
        self.preflop.check_defaults(opts)?;
        let mut post = Postflop::default();
        let mut earlier = self.preflop.actions.clone();
        for (index, s) in self.streets.iter().enumerate() {
            let r = &s.round;
            if r.bets.len() != 1 || !r.raises.is_empty() || s.sampling != Sampling::Balanced {
                return Err(
                    "A drill needs balanced sampling, one bet size and no postflop raises.".into(),
                );
            }
            let bet = r.bets[0];
            let (street, menus) = match index {
                0 => (Street::Flop, &mut post.flop),
                1 => (Street::Turn, &mut post.turn),
                _ => (Street::River, &mut post.river),
            };
            menus.push(Menu {
                to: vec![bet],
                all_in: false,
            });
            let tree = Tree::at_street(&game, &post, &earlier, street, MAX_NODES)?;
            r.check_defaults(Plan::defaults(tree.node_count(), index))?;
            let root = tree.root();
            if !root.choices().any(|(a, _)| a == Action::RaiseTo(bet)) {
                return Err(
                    "The saved bet is outside this seat's stack or the legal range.".into(),
                );
            }
            let node = tree.replay(&r.actions)?;
            if index + 1 == self.streets.len() {
                let actor = node.actor().ok_or("Choose a decision with action left.")?;
                let mut choices = node.choices().map(|(a, _)| a);
                if choices.len() != 2 {
                    return Err("Choose a decision with two available actions.".into());
                }
                let cost = node.bets().iter().max().unwrap() - node.bets()[actor];
                return Ok(DrillSpot {
                    actor,
                    pot: node.committed().iter().sum(),
                    cost,
                    bet,
                    rule: r.rule,
                    actions: [choices.next().unwrap(), choices.next().unwrap()],
                });
            }
            if node.actor().is_some() {
                return Err("Finish the earlier betting round.".into());
            }
            earlier.extend_from_slice(&r.actions);
        }
        Err("Choose a decision.".into())
    }
}
