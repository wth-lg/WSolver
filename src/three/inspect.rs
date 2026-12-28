use super::*;
use chop_solver::three::layers;

/// One acting hand. Zero mass leaves the prescribed policy inspectable
/// without implying the hand was played.
pub struct Hand<'a> {
    pub cards: [Card; 2],
    /// Starting weight times this seat's action probabilities alone.
    pub reach: f64,
    /// Divide by State::mass when positive for the conditional hand share.
    pub mass: f64,
    pub policy: &'a [f64],
}

pub enum Next<'a> {
    Decision {
        seat: usize,
        actions: &'a [Action],
        hands: Vec<Hand<'a>>,
    },
    /// A physical card is required even if no more betting is possible.
    River,
    End,
}

pub struct State<'a> {
    pub line: &'a [Step],
    /// The original turn board.
    pub board: [Card; 4],
    pub river: Option<Card>,
    /// Gross chips including all payments, even uncalled bets.
    pub pot: f32,
    /// Total contributions since turn start.
    pub paid: [f32; 3],
    /// Current street totals. Reset only by a river step.
    pub street: [f32; 3],
    /// Stacks before any terminal awards or refunds.
    pub remaining: [f32; 3],
    pub folded: [bool; 3],
    /// Current funding, final only at End. Includes any uncalled return.
    pub layers: Vec<Layer>,
    /// Sum of disjoint triple weights times the players' action reaches,
    /// excluding hands that hold the selected river. No chance factor.
    pub mass: f64,
    /// Probability from the root including the dealt card, if any.
    pub probability: f64,
    /// Conditional distribution by physical card on a supported turn
    /// prefix. At earlier decisions this assumes no more action evidence.
    pub rivers: Option<[f64; 52]>,
    pub next: Next<'a>,
}

impl State<'_> {
    /// Acting hand in either card order. Absent outside a decision or
    /// when the hand is outside the actor's board-filtered range.
    pub fn hand(&self, [a, b]: [Card; 2]) -> Option<&Hand<'_>> {
        let Next::Decision { hands, .. } = &self.next else {
            return None;
        };
        hands
            .iter()
            .find(|h| h.cards == [a, b] || h.cards == [b, a])
    }

    /// Chips to add for this column, even for a short call.
    pub fn cost(&self, column: usize) -> Option<f32> {
        let Next::Decision { seat, actions, .. } = &self.next else {
            return None;
        };
        Some(actions.get(column)?.amount - self.street.get(*seat)?)
    }

    /// Unmatched chips already included in the final layers.
    pub fn uncalled(&self) -> Option<(usize, f32)> {
        if !matches!(self.next, Next::End) {
            return None;
        }
        (0..3).find_map(|i| {
            let matched = self.paid[(i + 1) % 3].max(self.paid[(i + 2) % 3]);
            (self.paid[i] > matched).then(|| (i, self.paid[i] - matched))
        })
    }
}

pub(super) fn workspace(combos: [usize; 3]) -> usize {
    let max = combos.into_iter().max().unwrap();
    size_of::<State>()
        + 4 * size_of::<Layer>()
        + size_of::<[f64; 52]>()
        + (combos.iter().sum::<usize>() + max) * size_of::<f64>()
        + max * size_of::<Hand>()
}

pub(super) fn product(a: f64, b: f64) -> Result<f64, String> {
    let w = a * b;
    if w == 0. && a != 0. && b != 0. {
        return Err("positive reach underflow".into());
    }
    Ok(w)
}

pub(super) fn probability(mass: f64, total: f64) -> Result<f64, String> {
    let p = mass / total;
    if p == 0. && mass > 0. {
        return Err("positive probability underflow".into());
    }
    Ok(p)
}

fn mask(hand: &Combo) -> u64 {
    (1u64 << hand.cards[0]) | (1u64 << hand.cards[1])
}

impl Game {
    pub(super) fn weights(&self) -> [Vec<f64>; 3] {
        self.hands
            .each_ref()
            .map(|hands| hands.iter().map(|h| f64::from(h.weight)).collect())
    }

    // Add surviving mass directly. Subtracting blocker mass from the
    // total would erase rare rivers when a blocker is nearly certain.
    pub(super) fn support(
        &self,
        reach: &[Vec<f64>; 3],
        mut actor: Option<(usize, &mut [f64])>,
        mut rivers: Option<&mut [f64; 52]>,
        cancel: &AtomicBool,
    ) -> Result<f64, String> {
        let deck = self
            .board
            .iter()
            .fold((1u64 << 52) - 1, |m, c| m & !(1u64 << c));
        let mut total = 0.;
        for (i, a) in self.hands[0].iter().enumerate() {
            check(cancel)?;
            if reach[0][i] == 0. {
                continue;
            }
            for (j, b) in self.hands[1].iter().enumerate() {
                if a.overlaps(b) || reach[1][j] == 0. {
                    continue;
                }
                let taken = mask(a) | mask(b);
                for (k, c) in self.hands[2].iter().enumerate() {
                    if taken & mask(c) != 0 || reach[2][k] == 0. {
                        continue;
                    }
                    let w = product(product(reach[0][i], reach[1][j])?, reach[2][k])?;
                    total += w;
                    if let Some((seat, rows)) = &mut actor {
                        rows[[i, j, k][*seat]] += w;
                    }
                    if let Some(cards) = &mut rivers {
                        let mut left = deck & !(taken | mask(c));
                        while left != 0 {
                            cards[left.trailing_zeros() as usize] += w;
                            left &= left - 1;
                        }
                    }
                }
            }
        }
        check(cancel)?;
        Ok(total)
    }
}

pub(super) struct Cursor<'a> {
    pub node: &'a Branch,
    pub reach: [Vec<f64>; 3],
    pub river: Option<Card>,
    before: [f32; 3],
    street: [f32; 3],
    folded: [bool; 3],
}

impl Profile {
    pub(super) fn rows(
        &self,
        d: &Decision,
        river: Option<Card>,
    ) -> std::slice::ChunksExact<'_, f64> {
        self.policy[d.rows(&self.game, river)].chunks_exact(d.actions.len())
    }

    pub(super) fn follow(&self, line: &[Step], cancel: &AtomicBool) -> Result<Cursor<'_>, String> {
        check(cancel)?;
        let g = &self.game;
        let mut reach = g.weights();
        let mut node = &g.tree;
        let mut river = None;
        let mut before = [0.; 3];
        let mut street = [0.; 3];
        let mut folded = [false; 3];
        for step in line {
            match (node, *step) {
                (Branch::Decision(d), Step::Act { seat, action }) => {
                    if seat != d.seat {
                        return Err("wrong acting seat".into());
                    }
                    let col = d
                        .actions
                        .iter()
                        .position(|a| *a == action)
                        .ok_or("action is not in this menu")?;
                    for (weight, row) in reach[seat].iter_mut().zip(self.rows(d, river)) {
                        *weight = product(*weight, row[col])?;
                    }
                    folded[seat] = action.kind == Kind::Fold;
                    street[seat] = action.amount;
                    node = &d.children[col];
                }
                (Branch::River(next), Step::River(card)) => {
                    if card >= 52 || g.board.contains(&card) {
                        return Err("invalid or repeated river card".into());
                    }
                    for (weights, hands) in reach.iter_mut().zip(&g.hands) {
                        for (w, hand) in weights.iter_mut().zip(hands) {
                            if hand.holds(card) {
                                *w = 0.;
                            }
                        }
                    }
                    river = Some(card);
                    before = street;
                    street = [0.; 3];
                    node = next;
                }
                (Branch::End { .. }, _) => return Err("line continues past the end".into()),
                (Branch::River(_), _) => return Err("expected the river card".into()),
                _ => return Err("expected a betting action".into()),
            }
        }
        Ok(Cursor {
            node,
            reach,
            river,
            before,
            street,
            folded,
        })
    }

    /// Follow the exact public actions. Zero probability preserves legal
    /// continuations and policies, with no conditional river distribution.
    /// Arithmetic uses f64. A positive product or probability that rounds
    /// to zero returns an explicit underflow error.
    pub fn inspect<'a>(
        &'a self,
        line: &'a [Step],
        cancel: &AtomicBool,
    ) -> Result<State<'a>, String> {
        let g = &self.game;
        let Cursor {
            node,
            reach,
            river,
            before,
            street,
            folded,
        } = self.follow(line, cancel)?;
        let paid = [0, 1, 2].map(|i| before[i] + street[i]);
        let remaining = [0, 1, 2].map(|i| g.stacks[i] - paid[i]);
        let pot = g.pot + before.iter().sum::<f32>() + street.iter().sum::<f32>();
        let mut weights;
        let actor = if let Branch::Decision(d) = node {
            weights = vec![0.; g.hands[d.seat].len()];
            Some((d.seat, weights.as_mut_slice()))
        } else {
            weights = Vec::new();
            None
        };
        let mut rivers =
            (river.is_none() && !matches!(node, Branch::End { .. })).then_some([0.; 52]);
        let mass = g.support(&reach, actor, rivers.as_mut(), cancel)?;
        if mass == 0. {
            rivers = None;
        }
        if let Some(cards) = &mut rivers {
            for p in cards {
                *p = probability(*p, 42. * mass)?;
            }
        }
        let probability = probability(
            mass,
            if river.is_some() {
                42. * g.prior
            } else {
                g.prior
            },
        )?;
        let layers = if let Branch::End { pots, .. } = node {
            pots.clone()
        } else {
            layers(g.pot, paid, folded)
        };
        let next = match node {
            Branch::Decision(d) => {
                let mut hands = Vec::with_capacity(weights.len());
                for (i, ((hand, mass), policy)) in g.hands[d.seat]
                    .iter()
                    .zip(weights)
                    .zip(self.rows(d, river))
                    .enumerate()
                {
                    if !river.is_some_and(|c| hand.holds(c)) {
                        hands.push(Hand {
                            cards: hand.cards,
                            reach: reach[d.seat][i],
                            mass,
                            policy,
                        });
                    }
                }
                Next::Decision {
                    seat: d.seat,
                    actions: &d.actions,
                    hands,
                }
            }
            Branch::River(_) => Next::River,
            Branch::End { .. } => Next::End,
        };
        Ok(State {
            line,
            board: g.board,
            river,
            pot,
            paid,
            street,
            remaining,
            folded,
            layers,
            mass,
            probability,
            rivers,
            next,
        })
    }
}
