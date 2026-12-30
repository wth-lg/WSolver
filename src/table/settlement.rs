use super::{MAX_SEATS, Node, State};

/// Whole ticks by seat. Entries beyond the table size are zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settlement {
    /// All chips paid from the pot, including uncalled money.
    pub payouts: [u64; MAX_SEATS],
    /// Payout minus all contributions, relative to the original stack.
    pub net: [i64; MAX_SEATS],
    /// Seat and excess above the second highest contribution, if any.
    pub uncalled: Option<(usize, u32)>,
}

/// One pot awarded as a unit, with its own odd chips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pot {
    pub amount: u64,
    /// Bit i is set when seat i can win this pot.
    pub eligible: u16,
}

/// Who can win each part of a finished hand, before ranking any cards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pots {
    entries: [Pot; MAX_SEATS],
    count: usize,
    /// Seat and unmatched contribution returned before payout.
    pub uncalled: Option<(usize, u32)>,
}

impl Pots {
    /// Main pot, then side pots in increasing contribution order.
    pub fn layers(&self) -> &[Pot] {
        &self.entries[..self.count]
    }

    /// All chips at stake, without uncalled money.
    pub fn total(&self) -> u64 {
        self.layers().iter().map(|p| p.amount).sum()
    }

    pub(super) fn at(state: &State, bets: &[u32], ante: u32, starting_pot: u32) -> Option<Self> {
        if state.actor.is_some() {
            return None;
        }
        let mut entries = [Pot::default(); MAX_SEATS];
        let mut count = 0;
        let uncalled = distribute(state, bets, ante, starting_pot, |pot| {
            entries[count] = pot;
            count += 1;
        });
        Some(Self {
            entries,
            count,
            uncalled,
        })
    }
}

// Settlement and inspection share the same boundaries. The solver
// consumes one pot at a time without allocating a list.
#[inline]
fn distribute(
    state: &State,
    bets: &[u32],
    ante: u32,
    starting_pot: u32,
    mut visit: impl FnMut(Pot),
) -> Option<(usize, u32)> {
    // The validated bets plus ante fit each u32 stack. At most nine
    // contributions fit exactly in both u64 payouts and i64 differences.
    let n = bets.len();
    let mut paid = [0; MAX_SEATS];
    let (mut leader, mut second) = (0, 0);
    for (i, &bet) in bets.iter().enumerate() {
        paid[i] = bet + ante;
        if paid[i] > paid[leader] {
            second = paid[leader];
            leader = i;
        } else if i != leader {
            second = second.max(paid[i]);
        }
    }
    let excess = paid[leader] - second;

    paid[leader] = second;
    let mut floor = 0;
    let mut common = u64::from(starting_pot);
    let mut eligible = state.live;
    while eligible != 0 {
        // Only live contributions create boundaries. Folded money
        // still contributes up to its actual height.
        let ceiling = (0..n)
            .filter(|i| eligible & (1 << i) != 0)
            .map(|i| paid[i])
            .min()
            .unwrap();
        let mut amount = common;
        let participants = eligible;
        for (i, &p) in paid[..n].iter().enumerate() {
            amount += u64::from(p.min(ceiling).saturating_sub(floor));
            if p == ceiling {
                eligible &= !(1 << i);
            }
        }
        if amount > 0 {
            visit(Pot {
                amount,
                eligible: participants,
            });
        }
        common = 0;
        floor = ceiling;
    }
    (excess > 0).then_some((leader, excess))
}

impl Node<'_> {
    /// Main pot, side pots and any uncalled return at a terminal.
    pub fn pots(self) -> Option<Pots> {
        Pots::at(self.state(), self.bets(), self.tree.ante, 0)
    }

    /// Supply one high-hand strength per seat. Larger wins. Folded ranks are
    /// ignored. Split each pot equally, awarding odd ticks clockwise starting
    /// left of the button. No strength is needed to break an uncontested pot,
    /// but the slice must still have one entry per seat.
    pub fn settle<T: Ord>(self, strengths: &[T]) -> Result<Settlement, &'static str> {
        Settlement::from_bets(
            self.state(),
            self.bets(),
            self.tree.ante,
            0,
            self.tree.button,
            strengths,
        )
    }
}

impl Settlement {
    pub(super) fn from_bets<T: Ord>(
        state: &State,
        bets: &[u32],
        ante: u32,
        starting_pot: u32,
        button: usize,
        strengths: &[T],
    ) -> Result<Self, &'static str> {
        if state.actor.is_some() || strengths.len() != bets.len() {
            return Err("settle a terminal with one strength per seat");
        }

        let n = bets.len();
        let mut payouts = [0; MAX_SEATS];
        let uncalled = distribute(
            state,
            bets,
            ante,
            starting_pot,
            |Pot {
                 amount: pot,
                 eligible,
             }| {
                // Find all tied winners in one pass through eligible seats.
                let mut best = eligible.trailing_zeros() as usize;
                let mut winners = 1u16 << best;
                let mut rest = eligible & (eligible - 1);
                while rest != 0 {
                    let i = rest.trailing_zeros() as usize;
                    rest &= rest - 1;
                    match strengths[i].cmp(&strengths[best]) {
                        std::cmp::Ordering::Greater => {
                            best = i;
                            winners = 1 << i;
                        }
                        std::cmp::Ordering::Equal => winners |= 1 << i,
                        std::cmp::Ordering::Less => {}
                    }
                }
                if winners.is_power_of_two() {
                    payouts[best] += pot;
                    return;
                }
                let count = u64::from(winners.count_ones());
                let mut odd = pot % count;
                for offset in 1..=n {
                    let i = (button + offset) % n;
                    if winners & (1 << i) != 0 {
                        payouts[i] += pot / count + u64::from(odd > 0);
                        odd = odd.saturating_sub(1);
                    }
                }
            },
        );
        if let Some((i, extra)) = uncalled {
            payouts[i] += u64::from(extra);
        }
        let mut net = [0; MAX_SEATS];
        for (i, &bet) in bets.iter().enumerate() {
            net[i] = payouts[i] as i64 - i64::from(bet + ante);
        }
        Ok(Settlement {
            payouts,
            net,
            uncalled,
        })
    }
}
