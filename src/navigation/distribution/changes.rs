//! Attribute a change in an action rate over compatible deals.
use super::{Card, Distribution, Solved};
use chop_solver::cards::parse_board;

/// One acting hand reaching the decision in at least one solve.
/// Pairs are before and after. Shares and action rates are fractions.
#[derive(Debug, Clone, Copy)]
pub struct HandChange {
    pub cards: [Card; 2],
    pub shares: [f64; 2],
    /// Absent when this hand has no compatible deals on that side.
    pub rates: [Option<f64>; 2],
    /// Contribution from changing how this hand plays, in percentage points.
    pub strategy_pp: f64,
    /// Contribution from a change in its share of deals, in percentage points.
    pub composition_pp: f64,
}

impl HandChange {
    pub fn delta_pp(&self) -> f64 {
        self.strategy_pp + self.composition_pp
    }
}

/// Before and after action rates (fractions) and their signed difference
/// split into strategy and composition (percentage points).
#[derive(Debug)]
pub struct ActionChange {
    pub rates: [f64; 2],
    pub strategy_pp: f64,
    pub composition_pp: f64,
    /// In report order, excluding hands absent on both sides.
    pub hands: Vec<HandChange>,
}

fn shares(d: &Distribution<'_>, holding: Option<[Card; 2]>) -> Option<Vec<f64>> {
    let hands = &d.hands[d.decision.player];
    let mut weights: Vec<_> = match holding {
        None => hands.iter().map(|h| h.probability).collect(),
        Some(cards) => hands.iter().map(d.compatible(cards)?).collect(),
    };
    let total: f64 = weights.iter().sum();
    if total <= 0. {
        return None;
    }
    for w in &mut weights {
        *w /= total;
    }
    Some(weights)
}

impl Solved {
    /// Explain an action for two solutions on the same board with matching
    /// stakes, private ranges, public line and available actions there.
    /// Optionally fix the non-acting seat's cards. Returns None if either
    /// solve lacks deals in the selected population.
    ///
    /// For a hand with shares w and rates p, the difference in w*p is
    /// mean(w) * change(p) + change(w) * mean(p). This symmetric accounting
    /// splits the interaction evenly and reverses sign on exchanging solves.
    /// If a hand enters or leaves, its contribution is entirely composition.
    /// Neither term alone measures the causal effect of an intervention.
    pub fn compare_action(
        &self,
        after: &Solved,
        line: &[impl AsRef<str>],
        key: &str,
        holding: Option<[Card; 2]>,
    ) -> Result<Option<ActionChange>, String> {
        let a = self.tree.decision(line)?;
        let b = after.tree.decision(line)?;
        let column = a.choice(key)?.column;
        let from = self.tree.spot();
        let to = after.tree.spot();
        let board = parse_board(&from.board)?;
        if board != parse_board(&to.board)?
            || from.pot != to.pot
            || from.stack != to.stack
            || a.player != b.player
            || a.choices.len() != b.choices.len()
            || a.choices.iter().zip(&b.choices).any(|(x, y)| {
                x.key != y.key || x.column != y.column || x.action.amount != y.action.amount
            })
        {
            return Err(
                "Choose the same board, pot, stack and decision with matching actions.".into(),
            );
        }
        if let Some([x, y]) = holding
            && (x == y || x >= 52 || y >= 52 || board.contains(&x) || board.contains(&y))
        {
            return Err("Choose two distinct cards outside the board.".into());
        }
        for (left, right) in [
            (&from.oop_range, &to.oop_range),
            (&from.ip_range, &to.ip_range),
        ] {
            if left != right
                && chop_solver::range::parse_range(left, &board)?
                    != chop_solver::range::parse_range(right, &board)?
            {
                return Err("Choose matching weighted starting ranges.".into());
            }
        }
        let (Some(before), Some(after)) =
            (self.distribution(a.index)?, after.distribution(b.index)?)
        else {
            return Ok(None);
        };
        for (left, right) in before.hands.iter().zip(&after.hands) {
            if left.len() != right.len() || left.iter().zip(right).any(|(l, r)| l.combo != r.combo)
            {
                return Err("Choose matching weighted starting ranges.".into());
            }
        }
        let (Some(left), Some(right)) = (shares(&before, holding), shares(&after, holding)) else {
            return Ok(None);
        };
        let mut out = ActionChange {
            rates: [0.; 2],
            strategy_pp: 0.,
            composition_pp: 0.,
            hands: Vec::with_capacity(left.len()),
        };
        for (index, (&w0, &w1)) in left.iter().zip(&right).enumerate() {
            if w0 == 0. && w1 == 0. {
                continue;
            }
            let r0 = (w0 > 0.).then(|| f64::from(before.report.combos[index].strategy[column]));
            let r1 = (w1 > 0.).then(|| f64::from(after.report.combos[index].strategy[column]));
            let (strategy, composition) = match (r0, r1) {
                (Some(p), Some(q)) => ((w0 + w1) * (q - p) * 0.5, (w1 - w0) * (p + q) * 0.5),
                (Some(p), None) => (0., -w0 * p),
                (None, Some(q)) => (0., w1 * q),
                (None, None) => unreachable!(),
            };
            let row = HandChange {
                cards: before.hands[a.player][index].combo.cards,
                shares: [w0, w1],
                rates: [r0, r1],
                strategy_pp: strategy * 100.,
                composition_pp: composition * 100.,
            };
            out.rates[0] += w0 * r0.unwrap_or_default();
            out.rates[1] += w1 * r1.unwrap_or_default();
            out.strategy_pp += row.strategy_pp;
            out.composition_pp += row.composition_pp;
            out.hands.push(row);
        }
        Ok(Some(out))
    }
}
