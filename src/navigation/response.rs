//! Unilateral responses to one reported heads-up river strategy.

use super::{Decision, Next, Solved, Tree};
use crate::equity::river::{Mass, Plan};
use chop_solver::{
    cards::{Card, parse_board, parse_card},
    equity::{COMBOS, combo_index},
    range::{Combo, parse_range},
    solve::NodeReport,
};
use std::sync::atomic::{AtomicBool, Ordering};

mod preview;
pub mod prizes;
mod walk;
pub use preview::{Change, Continuation, Preview, Replacement};

/// Net chips from the start of the spot. The opponent keeps the reported strategy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Values {
    /// Both players continue with their reported mixes.
    pub profile: f64,
    /// This seat optimizes its remaining choices, respecting its locks.
    pub best_response: f64,
}

impl Values {
    /// Extra chips from adapting alone. Subject to floating-point rounding.
    pub fn gain(self) -> f64 {
        self.best_response - self.profile
    }

    fn conditional(self, mass: f64) -> Result<Self, String> {
        let profile = self.profile / mass;
        let best_response = self.best_response / mass;
        if !profile.is_finite() || !best_response.is_finite() {
            return Err("non-finite river response".into());
        }
        Ok(Self {
            profile,
            best_response,
        })
    }
}

#[derive(Debug)]
pub struct Hand<V = Values> {
    /// Board-filtered starting combo with the original input weight.
    pub combo: Combo,
    /// Input weight times this seat's own action frequencies before the decision.
    pub reach: f64,
    /// Sum of the opposing reaches compatible with these two cards. Multiply
    /// by `reach` for joint mass, or by an EV for the opponent-weighted payoff.
    pub opponent_mass: f64,
    /// Conditional on this hand, even at zero own reach. Absent only when
    /// no compatible opponent reaches the decision.
    pub values: Option<V>,
}

/// The actor's choices in [Decision::choices] column order.
#[derive(Debug)]
pub struct Actions<'a, V = Values> {
    pub strategy: &'a [f32],
    /// If true the entire mix is required. Individual prices are diagnostic.
    pub locked: bool,
    /// Commit to each action, then play the profile or optimize later choices.
    /// Includes unplayed actions. Absent without compatible opposing reach.
    pub prices: Option<&'a [V]>,
}

#[derive(Debug)]
pub struct Response<'a, V = Values> {
    pub decision: &'a Decision,
    /// Probability of this line given a legal starting deal.
    pub probability: f64,
    /// Conditional EVs for OOP and IP, absent on a zero-probability line.
    /// Each best response is a separate experiment against the original opponent.
    pub aggregate: Option<[V; 2]>,
    /// OOP and IP, each in the same combo order as its reports.
    pub hands: [Vec<Hand<V>>; 2],
    report: &'a NodeReport,
    locked: Vec<bool>,
    prices: Vec<V>,
}

impl<V> Response<'_, V> {
    /// Look up a row in `hands[decision.player]`. Unknown rows return None.
    pub fn actions(&self, row: usize) -> Option<Actions<'_, V>> {
        let strategy = &self.report.combos.get(row)?.strategy;
        let width = strategy.len();
        Some(Actions {
            strategy,
            locked: self.locked[row],
            prices: self.hands[self.report.player]
                .get(row)?
                .values
                .as_ref()
                .map(|_| &self.prices[row * width..(row + 1) * width]),
        })
    }
}

// Keep the common scale until after weighting a chip change. Dividing first
// can round away significant digits on a subnormal line.
struct LineMass {
    joint: f64,
    start: f64,
}

impl Solved {
    /// Evaluate one decision on a complete starting river, without training.
    /// Earlier streets lack the policies after the deal. Run off the UI thread.
    /// Each response uses only the player’s own cards and public actions.
    /// The opponent plays the reported f32 mixes, including off the line.
    /// The walk visits every continuation, including zero-frequency actions,
    /// with scratch proportional to the two ranges times the betting depth.
    /// Cancellation, invalid indices and unrepresentable reach return an error.
    ///
    /// ```
    /// # fn example() -> Result<(), String> {
    /// use wsolver::{DEMO, from_json, navigation::Tree};
    /// let solved = Tree::new(from_json(DEMO.as_bytes())?)?.solve()?;
    /// let at = solved.tree().decision(&["bet:10"])?;
    /// let r = solved.river_response(at.index, &false.into())?;
    /// let prices = r.actions(0).unwrap().prices.unwrap();
    /// assert_eq!(prices[at.choice("fold")?.column].profile, 0.0);
    /// if let Some([_, ip]) = r.aggregate {
    ///     println!("IP can gain {} chips here", ip.gain());
    /// }
    /// # Ok(()) }
    /// # example().unwrap();
    /// ```
    pub fn river_response(
        &self,
        index: usize,
        cancel: &AtomicBool,
    ) -> Result<Response<'_>, String> {
        Ok(self.evaluate_river(index, cancel, None)?.0)
    }

    fn evaluate_river(
        &self,
        index: usize,
        cancel: &AtomicBool,
        overlay: Option<&preview::Overlay<'_>>,
    ) -> Result<(Response<'_>, LineMass), String> {
        check(cancel)?;
        self.require_free_frequency()?;
        self.tree().check_actions(self.solution())?;
        self.tree()
            .evaluate(&self.solution().nodes, index, cancel, overlay, None, Ok)
    }
}

impl Tree {
    fn evaluate<'a, V>(
        &'a self,
        reports: &'a [NodeReport],
        index: usize,
        cancel: &AtomicBool,
        overlay: Option<&preview::Overlay<'_>>,
        prizes: Option<&prizes::Profile<'_>>,
        finish: impl Fn(Values) -> Result<V, String>,
    ) -> Result<(Response<'a, V>, LineMass), String> {
        let decision = self
            .decisions()
            .get(index)
            .ok_or("unknown decision index")?;
        let spot = self.spot();
        let board = parse_board(&spot.board)?;
        if board.len() != 5 {
            return Err("river response requires a starting river".into());
        }
        let local;
        let plan = if let Some(profile) = prizes {
            &profile.plan
        } else {
            local = Plan::from_board(&board, [&spot.oop_range, &spot.ip_range])?;
            &local
        };
        let ranges = plan.combos();
        let mut reach = ranges.map(|hands| {
            hands
                .iter()
                .map(|h| f64::from(h.weight))
                .collect::<Vec<_>>()
        });
        let mut masses = vec![Mass::default(); ranges[0].len().max(ranges[1].len())];
        plan.profile_masses(0, &reach[1], &mut masses[..ranges[0].len()]);
        let root: f64 = reach[0].iter().zip(&masses).map(|(w, m)| w * live(m)).sum();
        let mut paid = [0.; 2];
        for (depth, key) in decision.line.iter().enumerate() {
            let parent = self.decision(&decision.line[..depth])?;
            let choice = parent.choice(key)?;
            let actor = parent.player;
            let report = &reports[parent.index];
            if prizes.is_none() {
                validate(parent, report, ranges[actor])?;
            }
            for (weight, row) in reach[actor].iter_mut().zip(&report.combos) {
                *weight = extend(*weight, row.strategy[choice.column])?;
            }
            paid[actor] = f64::from(choice.action.amount);
        }

        let mut selected = walk::Selected {
            decision,
            locked: vec![false; ranges[decision.player].len()],
            prices: vec![Values::default(); ranges[decision.player].len() * decision.choices.len()],
        };
        let values = walk::Walk {
            tree: self,
            reports,
            prizes,
            overlay,
            board: &board,
            plan,
            cancel,
            masses: &mut masses,
        }
        .evaluate(paid, reach.each_ref().map(Vec::as_slice), &mut selected)?;
        let mut hands = [Vec::new(), Vec::new()];
        // Keep conditional EVs accurate even when the public probability is
        // subnormal. A deal has at most 12 f32 factors (two weights, check,
        // bet and eight raises), each >= 2^-149 when positive. Scaling by
        // 2^900 keeps their products normal, with ample room for chip sums
        // over fewer than 2^22 pairs. Unscale at the final division.
        let scale = 2.0_f64.powi(900);
        let mut totals = [Values::default(); 2];
        let mut joint = 0.;
        for seat in 0..2 {
            let mass = &mut masses[..ranges[seat].len()];
            plan.profile_masses(seat, &reach[1 - seat], mass);
            hands[seat].reserve(mass.len());
            for (i, m) in mass.iter().enumerate() {
                let own = reach[seat][i];
                let opponent_mass = live(m);
                let value = values[seat][i];
                let conditional = if opponent_mass > 0. {
                    let weight = own * scale;
                    if seat == 0 {
                        joint += weight * opponent_mass;
                    }
                    totals[seat].profile += weight * value.profile;
                    totals[seat].best_response += weight * value.best_response;
                    if seat == decision.player {
                        let width = decision.choices.len();
                        for price in &mut selected.prices[i * width..(i + 1) * width] {
                            *price = price.conditional(opponent_mass)?;
                        }
                    }
                    Some(finish(value.conditional(opponent_mass)?)?)
                } else {
                    None
                };
                hands[seat].push(Hand {
                    combo: ranges[seat][i],
                    reach: own,
                    opponent_mass,
                    values: conditional,
                });
            }
        }
        let mass = LineMass {
            joint,
            start: scale * root,
        };
        let mut probability = 0.;
        let mut aggregate = None;
        if joint > 0. {
            probability = joint / mass.start;
            if !(probability > 0. && probability.is_finite()) {
                return Err("invalid river line probability".into());
            }
            aggregate = Some([
                finish(totals[0].conditional(joint)?)?,
                finish(totals[1].conditional(joint)?)?,
            ]);
        }
        check(cancel)?;
        let result = Response {
            decision,
            probability,
            aggregate,
            hands,
            report: &reports[index],
            locked: selected.locked,
            prices: selected
                .prices
                .into_iter()
                .map(finish)
                .collect::<Result<_, _>>()?,
        };
        Ok((result, mass))
    }
}

fn live(m: &Mass) -> f64 {
    m.win + m.tie + m.loss
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("river response cancelled".into());
    }
    Ok(())
}

fn extend(weight: f64, p: f32) -> Result<f64, String> {
    let next = weight * f64::from(p);
    if weight > 0. && p > 0. && next == 0. {
        return Err("river reach underflow".into());
    }
    Ok(next)
}

fn validate(d: &Decision, r: &NodeReport, hands: &[Combo]) -> Result<(), String> {
    let width = d.choices.len();
    if r.combos.len() != hands.len()
        || d.choices
            .iter()
            .enumerate()
            .any(|(i, c)| c.column != i || !c.action.amount.is_finite())
    {
        return Err("invalid river action or hand count".into());
    }
    for (row, h) in r.combos.iter().zip(hands) {
        let (a, b) = row.cards.split_at_checked(2).ok_or("invalid river hand")?;
        if h.cards != [parse_card(a)?, parse_card(b)?]
            || row.weight != h.weight
            || row.strategy.len() != width
            || row.strategy.iter().any(|p| !(0.0..=1.).contains(p))
            || (row.strategy.iter().sum::<f32>() - 1.).abs() > 2. * width as f32 * f32::EPSILON
        {
            return Err("invalid river strategy or hand order".into());
        }
    }
    Ok(())
}
