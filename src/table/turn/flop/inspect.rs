use super::{AtomicBool, Card, Game, Ordering, Solution, ThreadPool, evaluate::Walk};
use crate::table::{
    streets::Street,
    turn::{
        Decision, Reading,
        inspect::{inspect, priced},
    },
};

impl Game {
    pub fn seats(&self) -> [usize; 2] {
        self.turns.branches[0].data.plan.runouts().chance().seats()
    }
}

impl Solution {
    /// Prices in ticks since the flop. Supply only the later public
    /// cards seen by the actor. Reach includes all revealed cards and
    /// all previous actions since the flop, in the conditional game.
    pub fn inspect(
        &self,
        node: usize,
        runout: &[Card],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Decision>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let g = &self.game;
        let at = g
            .tree()
            .node(node)
            .ok_or("Choose a decision in this game.")?;
        let s = at.actor().ok_or("Betting has finished here.")?;
        match (at.street(), runout) {
            (Street::Flop, []) => {
                let mut walk = Walk::new(g, pool, stop);
                let n = g.layout.hands[s];
                let mut support = vec![0.; n];
                if !walk.walk(s, &self.policy, true, |e, b| {
                    let profile = &self.policy[b.data.span.clone()];
                    if !e.pass(s, profile, pool, stop, true) {
                        return false;
                    }
                    if node != 0 {
                        let m = b.links[1 - s].len();
                        let opp = &e.turn.reach[1 - s][node * m..(node + 1) * m];
                        let reach = e.plan.support(s, None, opp, pool);
                        for (l, x) in b.links[s].iter().zip(reach) {
                            support[l.parent] += l.given_hand * x;
                        }
                    }
                    true
                }) {
                    return Ok(None);
                }
                if node == 0 {
                    support.fill(1.);
                }
                let start = g.rows[node].as_ref().unwrap().cells.start;
                Ok(Some(priced(
                    at,
                    None,
                    g.seats()[s],
                    &self.policy[start..],
                    g.hands()[s],
                    &support,
                    &walk.opening,
                )))
            }
            (Street::Turn, [t]) | (Street::River, [t, _]) => {
                let b = g
                    .turns
                    .branches
                    .iter()
                    .find(|b| b.card == *t)
                    .ok_or("This turn is outside the study or fully blocked.")?;
                let p = &b.data.plan;
                let Some(mut d) = inspect(
                    p,
                    &self.policy[b.data.span.clone()],
                    node,
                    runout.get(1).copied(),
                    pool,
                    stop,
                )?
                else {
                    return Ok(None);
                };
                d.card = runout.last().copied();
                // This child assumed the specified turn was already dealt.
                // Restore its probability in both joint and private weights.
                d.reach *= b.probability;
                let hands = p.runouts().chance().hands()[s];
                for h in &mut d.hands {
                    let i = hands.binary_search_by_key(&h.combo, |x| x.combo).unwrap();
                    h.reach *= b.probability;
                    h.support *= b.links[s][i].given_hand;
                }
                Ok(Some(d))
            }
            _ => Err("Use no later card on the flop, one on the turn and two on the river."),
        }
    }
    /// Convert each possible move into big blinds, including the
    /// original preflop payment in whole-hand results.
    pub fn read(
        &self,
        node: usize,
        runout: &[Card],
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Reading>, &'static str> {
        let Some(d) = self.inspect(node, runout, pool, stop)? else {
            return Ok(None);
        };
        Ok(Some(Reading::from_decision(
            d,
            self.game.tree().node(node).unwrap(),
            self.game.chips(),
        )))
    }
}
