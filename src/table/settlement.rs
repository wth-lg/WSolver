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

impl Node<'_> {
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
        let mut payouts = [0; MAX_SEATS];
        payouts[leader] = u64::from(excess);
        paid[leader] = second;

        // Only live cutoffs create pots. Folded money contributes up to its
        // actual height without creating extra odd-chip decisions.
        let mut common = u64::from(starting_pot);
        let mut floor = 0;
        let mut eligible = state.live;
        while eligible != 0 {
            let seats = (0..n).filter(|&i| eligible & (1 << i) != 0);
            let ceiling = seats.clone().map(|i| paid[i]).min().unwrap();
            let best = seats.clone().map(|i| &strengths[i]).max().unwrap();
            let mut winners = 0u16;
            for i in seats {
                if &strengths[i] == best {
                    winners |= 1 << i;
                }
            }
            let pot = common
                + paid[..n]
                    .iter()
                    .map(|&p| u64::from(p.min(ceiling).saturating_sub(floor)))
                    .sum::<u64>();
            common = 0;
            let count = u64::from(winners.count_ones());
            let mut odd = pot % count;
            for offset in 1..=n {
                let i = (button + offset) % n;
                if winners & (1 << i) != 0 {
                    payouts[i] += pot / count + u64::from(odd > 0);
                    odd = odd.saturating_sub(1);
                }
                if paid[i] == ceiling {
                    eligible &= !(1 << i);
                }
            }
            floor = ceiling;
        }
        let mut net = [0; MAX_SEATS];
        for (i, &bet) in bets.iter().enumerate() {
            net[i] = payouts[i] as i64 - i64::from(bet + ante);
        }
        Ok(Settlement {
            payouts,
            net,
            uncalled: (excess > 0).then_some((leader, excess)),
        })
    }
}
