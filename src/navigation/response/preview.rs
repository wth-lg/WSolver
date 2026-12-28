use super::*;

/// One physical hand, in either card order, and its full replacement policy.
/// Supply probabilities in [Decision::choices] column order, including zeros.
/// Values are used as given. The sum must be within one f32 epsilon of one.
#[derive(Debug)]
pub struct Replacement<'a> {
    pub cards: [Card; 2],
    pub strategy: &'a [f32],
}

/// Two estimates for one seat, in net chips since the river began.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    pub original: Values,
    pub candidate: Values,
    profile_delta: f64,
}

impl Change {
    /// Candidate minus original when this seat adapts. A positive opponent
    /// delta means that opponent can earn more against the edit. Differences
    /// below the precision of the two full response values can round to zero.
    pub fn best_response_delta(self) -> f64 {
        self.candidate.best_response - self.original.best_response
    }

    /// Candidate minus original when both players follow their assigned mixes.
    /// At the root this weights the local change by line reach before rounding,
    /// so it can resolve changes hidden by subtracting two nearly equal EVs.
    pub fn profile_delta(self) -> f64 {
        self.profile_delta
    }
}

/// Opponent's best response given these cards at the edited line. Values
/// are in net chips per compatible deal, even if this hand never takes the line.
#[derive(Debug)]
pub struct Continuation {
    pub cards: [Card; 2],
    /// Opponent's starting weight times their own earlier action frequencies.
    pub reach: f64,
    /// Compatible editing player's reach, excluding this opponent's reach.
    /// Multiply either conditional value by this mass for the unnormalized payoff.
    pub actor_mass: f64,
    pub original: f64,
    pub candidate: f64,
}

impl Continuation {
    /// Signed change in conditional best-response chips for this hand.
    pub fn delta(&self) -> f64 {
        self.candidate - self.original
    }
}

/// Estimates for this game and its reported f32 policies. Neither rounding
/// nor an aggregate improvement certifies an equilibrium or a safe edit.
#[derive(Debug)]
pub struct Preview {
    /// Edited seat, 0 for OOP or 1 for IP. All seat arrays use that order.
    pub player: usize,
    /// Public line probability from the river start, unchanged by the edit.
    pub probability: f64,
    /// Per legal starting deal. Either seat may deviate separately from the root.
    pub root: [Change; 2],
    /// Per deal reaching this decision, absent when the line has zero mass.
    pub line: Option<[Change; 2]>,
    /// All opponent hands with positive compatible actor mass, in report order.
    pub opponent: Vec<Continuation>,
}

impl Preview {
    /// Largest signed opponent delta, including zero-reach hands. Negative
    /// means all supported hands lost value. None means there was no support.
    pub fn largest_increase(&self) -> Option<&Continuation> {
        self.opponent
            .iter()
            .max_by(|a, b| a.delta().total_cmp(&b.delta()))
    }

    /// Hand with the largest change by magnitude, in either direction.
    pub fn largest_change(&self) -> Option<&Continuation> {
        self.opponent
            .iter()
            .max_by(|a, b| a.delta().abs().total_cmp(&b.delta().abs()))
    }
}

pub(super) struct Overlay<'a> {
    pub index: usize,
    pub rows: Vec<Option<&'a [f32]>>,
}

impl<'a> Overlay<'a> {
    fn new(before: &Response<'_>, edits: &[Replacement<'a>]) -> Result<Self, String> {
        let d = before.decision;
        let hands = &before.hands[d.player];
        if edits.is_empty() || edits.len() > hands.len() {
            return Err("expected one replacement per edited river hand".into());
        }
        let mut by_cards = [usize::MAX; COMBOS];
        for (i, hand) in hands.iter().enumerate() {
            let [a, b] = hand.combo.cards;
            by_cards[combo_index(a, b)] = i;
        }
        let mut rows = Vec::new();
        rows.try_reserve_exact(hands.len())
            .map_err(|_| "cannot allocate river edits")?;
        rows.resize(hands.len(), None);
        for edit in edits {
            let [a, b] = edit.cards;
            if a == b || a >= 52 || b >= 52 {
                return Err("invalid river hand".into());
            }
            let i = by_cards[combo_index(a, b)];
            let row = rows
                .get_mut(i)
                .ok_or("hand outside the acting river range")?;
            if before.locked[i] {
                return Err("cannot replace a locked river strategy".into());
            }
            if row.is_some() {
                return Err("duplicate river hand".into());
            }
            let mix = edit.strategy;
            if mix.len() != d.choices.len()
                || mix.iter().any(|p| !(0.0..=1.).contains(p))
                || (mix.iter().copied().map(f64::from).sum::<f64>() - 1.).abs()
                    > f64::from(f32::EPSILON)
            {
                return Err("expected one probability per legal action summing to one".into());
            }
            *row = Some(mix);
        }
        Ok(Self {
            index: d.index,
            rows,
        })
    }
}

impl Solved {
    /// Preview a policy change at one decision borrowed from this solve.
    /// Reprices the line and the whole starting river without training or
    /// changing the report. Each best response respects locks and uses only
    /// public history and that player's cards. Run off the UI thread.
    /// Rejects empty edits, duplicate, absent or locked hands, invalid mixes,
    /// foreign decisions, incomplete rivers, unrepresentable reach and cancellation.
    ///
    /// ```
    /// # fn example() -> Result<(), String> {
    /// use wsolver::{DEMO, from_json, navigation::{Tree, response::Replacement}};
    /// let s = Tree::new(from_json(DEMO.as_bytes())?)?.solve()?;
    /// let d = s.tree().decision(&["bet:10"])?;
    /// let cards = s.river_response(d.index, &false.into())?.hands[d.player][0].combo.cards;
    /// let mut mix = vec![0.; d.choices.len()];
    /// mix[d.choice("fold")?.column] = 1.;
    /// let p = s.preview_river(d, &[Replacement { cards, strategy: &mix }], &false.into())?;
    /// println!("Opponent BR change: {} chips", p.root[1-d.player].best_response_delta());
    /// # Ok(()) }
    /// # example().unwrap();
    /// ```
    pub fn preview_river(
        &self,
        decision: &Decision,
        edits: &[Replacement<'_>],
        cancel: &AtomicBool,
    ) -> Result<Preview, String> {
        check(cancel)?;
        let index = decision.index;
        if !self
            .tree()
            .decisions()
            .get(index)
            .is_some_and(|d| std::ptr::eq(d, decision))
        {
            return Err("choose a decision from this solve".into());
        }
        let player = decision.player;
        let mut before = self.river_response(index, cancel)?;
        let overlay = Overlay::new(&before, edits)?;
        let probability = before.probability;
        let original = before.aggregate;
        // Only the opponent rows are needed across the two line walks.
        let prior = std::mem::take(&mut before.hands[1 - player]);
        drop(before);
        let (after, mass) = self.evaluate_river(index, cancel, Some(&overlay))?;
        // The edit cannot affect either player's reach before this decision.
        let mut opponent = Vec::new();
        opponent
            .try_reserve_exact(prior.len())
            .map_err(|_| "cannot allocate river continuations")?;
        opponent.extend(
            prior
                .iter()
                .zip(&after.hands[1 - player])
                .filter_map(|(h, changed)| {
                    Some(Continuation {
                        cards: h.combo.cards,
                        reach: h.reach,
                        actor_mass: h.opponent_mass,
                        original: h.values?.best_response,
                        candidate: changed.values?.best_response,
                    })
                }),
        );
        drop(prior);
        let pair = |a: [Values; 2], b: [Values; 2]| {
            std::array::from_fn(|i| Change {
                original: a[i],
                candidate: b[i],
                profile_delta: b[i].profile - a[i].profile,
            })
        };
        let line = original.zip(after.aggregate).map(|(a, b)| pair(a, b));
        drop(after);
        let root = if index == 0 {
            line.ok_or("missing starting river mass")?
        } else {
            let root = |edit| {
                self.evaluate_river(0, cancel, edit)?
                    .0
                    .aggregate
                    .ok_or_else(|| "missing starting river mass".to_owned())
            };
            let mut changes = pair(root(None)?, root(Some(&overlay))?);
            // Only profile play has a fixed prefix. A responding opponent
            // can change earlier actions, even on a line with zero reach.
            for (i, change) in changes.iter_mut().enumerate() {
                change.profile_delta =
                    line.map_or(0., |here| here[i].profile_delta * mass.joint / mass.start);
            }
            changes
        };
        check(cancel)?;
        Ok(Preview {
            player,
            probability,
            root,
            line,
            opponent,
        })
    }
}
