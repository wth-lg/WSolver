use super::{AtomicBool, Card, Ordering, Solution, ThreadPool};
pub use crate::table::turn::{RiverReport as CardReport, RiverRow as CardRow};
use crate::table::{streets::Street, turn::Breakdown};

impl Solution {
    /// Compare the next visible card, conditional on the played line.
    /// The node must precede that street's first action. The reported
    /// hand always belongs to the actor at that node.
    pub fn next_cards(
        &self,
        node: usize,
        seen: &[Card],
        combo: Option<u16>,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<CardReport>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let g = &self.game;
        let at = g
            .tree()
            .node(node)
            .ok_or("Choose a decision in this game.")?;
        let s = at.actor().ok_or("Betting has finished here.")?;
        let (deck, hands): (Vec<Card>, _) = match (at.street(), seen) {
            (Street::Turn, []) => (g.cards().map(|v| v.0).collect(), g.hands()[s]),
            (Street::River, [t]) => {
                let next = g.turns.get(*t).ok_or("Choose a turn in this study.")?;
                let r = next.plan.runouts();
                (r.cards().collect(), r.chance().hands()[s])
            }
            _ => return Err("Compare turns from the flop or rivers from a turn."),
        };
        let transitions = &g.turns.branches[0].data.plan.rows;
        if !transitions
            .iter()
            .flatten()
            .any(|r| r.street != at.street() && r.children.contains(&node))
        {
            return Err("Compare the next card before any bets on its street.");
        }
        if let Some(h) = combo
            && hands.binary_search_by_key(&h, |x| x.combo).is_err()
        {
            return Err("Choose a hand in the next player's range.");
        }
        let actions = at.choices().map(|(a, _)| a).collect::<Vec<_>>();
        let n = actions.len();
        let mut cards = Vec::with_capacity(deck.len());
        // Each turn inspection can itself use the full traversal budget.
        // Keep only the compact row before moving to the following card.
        let mut path = seen.to_vec();
        for card in deck {
            path.push(card);
            let Some(d) = self.inspect(node, &path, pool, stop)? else {
                return Ok(None);
            };
            path.pop();
            cards.push(CardRow::summarize(d, n, combo, g.chips(), s));
        }
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let range = Breakdown::combine(n, cards.iter().filter_map(|r| r.range.as_ref()))
            .ok_or("No hands played this line in the solution.")?;
        let hand = Breakdown::combine(n, cards.iter().filter_map(|r| r.hand.as_ref()));
        Ok(Some(CardReport {
            node,
            seat: g.seats()[s],
            actions,
            cards,
            combo,
            range,
            hand,
        }))
    }
}
