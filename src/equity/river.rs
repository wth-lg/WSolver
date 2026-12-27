//! Exact heads-up Hold'em river comparisons. Reuse a [`Plan`] and caller-owned
//! output slices as reach changes. Each update takes linear time and no heap
//! allocation. Seat 0 is OOP and seat 1 is IP.
//!
//! Reach replaces the parsed opponent weights. To start with those weights,
//! collect `plan.combos()[opponent].iter().map(|h| h.weight)`. Neither output
//! includes the hero's own reach or divides by compatible opponent mass.

use super::{COMBOS, Card, Combo, combo_cards, combo_index, evaluate, parse_board, parse_range};

#[cfg(test)]
mod tests;

/// Unnormalized opponent mass after card removal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mass {
    pub win: f64,
    pub tie: f64,
    pub loss: f64,
}

/// Chip amounts use the same units as the starting pot.
#[derive(Clone, Copy, Debug)]
pub struct Terminal {
    pub pot: f32,
    /// Chips each player put in since the start of the street.
    pub committed: [f32; 2],
    /// Amount removed from the final pot before awarding or splitting it.
    pub deduction: f32,
    /// Folding seat, or `None` at showdown.
    pub folder: Option<usize>,
}

impl Terminal {
    /// Showdown with no deduction.
    pub fn new(pot: f32, committed: [f32; 2]) -> Self {
        Self {
            pot,
            committed,
            deduction: 0.,
            folder: None,
        }
    }
}

const ABSENT: u16 = u16::MAX;

struct Hand {
    cards: [Card; 2],
    row: [u16; 2],
}

/// The sorted union of both ranges. An identical combo shares one record.
pub struct Plan {
    ranges: [Box<[Combo]>; 2],
    hands: Box<[Hand]>,
    tier_sizes: Box<[u16]>,
}

impl Plan {
    /// Parse a five-card board and two native ranges. Board cards and
    /// zero-weight combos drop out. A hand with no legal opponent stays in.
    pub fn new(board: &str, ranges: [&str; 2]) -> Result<Self, String> {
        if board.len() + ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
            return Err("river input exceeds 1 MiB".into());
        }
        let board = parse_board(board)?;
        let &[c, d, e, f, g] = board.as_slice() else {
            return Err("expected five river board cards".into());
        };
        let ranges = [
            parse_range(ranges[0], &board)?,
            parse_range(ranges[1], &board)?,
        ];
        let mut rows = [[ABSENT; 2]; COMBOS];
        for (side, range) in ranges.iter().enumerate() {
            for (i, combo) in range.iter().enumerate() {
                let [a, b] = combo.cards;
                rows[combo_index(a, b)][side] = i as u16;
            }
        }
        let mut hands = Vec::new();
        for (i, row) in rows.into_iter().enumerate() {
            if row != [ABSENT; 2] {
                let [a, b] = combo_cards(i);
                hands.push((
                    evaluate(&[a, b, c, d, e, f, g]),
                    Hand { cards: [a, b], row },
                ));
            }
        }
        hands.sort_unstable_by_key(|h| h.0);
        let tier_sizes = hands
            .chunk_by(|a, b| a.0 == b.0)
            .map(|tier| tier.len() as u16)
            .collect();
        Ok(Self {
            ranges: ranges.map(Vec::into_boxed_slice),
            hands: hands.into_iter().map(|(_, h)| h).collect(),
            tier_sizes,
        })
    }

    /// Reach and output slices follow this order, one element per combo.
    pub fn combos(&self) -> [&[Combo]; 2] {
        [&self.ranges[0], &self.ranges[1]]
    }

    /// Heap payload retained by this plan, excluding allocator overhead.
    pub fn heap_bytes(&self) -> usize {
        self.combos().into_iter().map(size_of_val).sum::<usize>()
            + size_of_val(&*self.hands)
            + size_of_val(&*self.tier_sizes)
    }

    /// Overwrite one row per hero combo. Reach must be finite and nonnegative.
    pub fn masses(&self, hero: usize, reach: &[f32], out: &mut [Mass]) -> Result<(), &'static str> {
        self.update(hero, reach, out, |weights, all, out| {
            self.showdown(hero, weights, all, |i, m| {
                out[i].win += m.win;
                out[i].tie += m.tie;
                out[i].loss += m.loss;
            });
        })
    }

    /// Overwrite each hero's counterfactual chip payoff from street start.
    /// The pot must be positive. Commitments and deduction are nonnegative
    /// and the deduction cannot exceed the pot plus both commitments.
    pub fn values(
        &self,
        hero: usize,
        reach: &[f32],
        terminal: Terminal,
        out: &mut [f64],
    ) -> Result<(), &'static str> {
        let Terminal {
            pot,
            committed,
            deduction,
            folder,
        } = terminal;
        if hero > 1 || folder.is_some_and(|i| i > 1) {
            return Err("expected seat 0 or 1");
        }
        let [a, b] = committed.map(f64::from);
        let total = f64::from(pot) + a + b;
        if !total.is_finite()
            || pot <= 0.
            || a < 0.
            || b < 0.
            || !(0.0..=total).contains(&f64::from(deduction))
        {
            return Err("invalid pot, commitment or deduction");
        }
        let net = f64::from(pot) - f64::from(deduction);
        let own = f64::from(committed[hero]);
        let other = f64::from(committed[1 - hero]);
        let loss = -own;
        let win = net + other;
        let tie = 0.5 * (net + (other - own));
        self.update(hero, reach, out, |weights, all, out| {
            if let Some(seat) = folder {
                let payoff = if seat == hero { loss } else { win };
                for h in &self.hands {
                    if let Some(value) = out.get_mut(h.row[hero] as usize) {
                        *value += payoff * all.available(h.cards, h.weight(1 - hero, weights));
                    }
                }
            } else {
                self.showdown(hero, weights, all, |i, m| {
                    out[i] += m.win * win + m.tie * tie + m.loss * loss;
                });
            }
        })
    }

    fn update<T: Default + Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        out: &mut [T],
        mut run: impl FnMut(&[f32], Sums, &mut [T]),
    ) -> Result<(), &'static str> {
        if hero > 1
            || out.len() != self.ranges[hero].len()
            || reach.len() != self.ranges[1 - hero].len()
        {
            return Err("expected a valid seat and one entry per combo");
        }
        let (mut low, mut high) = (u32::MAX, 0);
        for &w in reach {
            if !w.is_finite() || w < 0. {
                return Err("reach must be finite and nonnegative");
            }
            if w > 0. {
                let exp = w.to_bits() >> 23;
                low = low.min(exp);
                high = high.max(exp);
            }
        }
        out.fill(T::default());
        let mut apply = |weights: &[f32]| {
            let mut all = Sums::EMPTY;
            for (h, &w) in self.ranges[1 - hero].iter().zip(weights) {
                all.add(h.cards, f64::from(w));
            }
            run(weights, all, out);
        };
        // A band needs 24 significand bits + 18 exponent steps + 11 bits
        // for at most 1081 additions. Blocker subtraction is exact in f64.
        if high.saturating_sub(low) <= 18 {
            apply(reach);
        } else {
            let mut band = [0.; COMBOS];
            for start in (low..=high).step_by(19) {
                for (slot, &w) in band.iter_mut().zip(reach) {
                    *slot = if (start..start + 19).contains(&(w.to_bits() >> 23)) {
                        w
                    } else {
                        0.
                    };
                }
                apply(&band[..reach.len()]);
            }
        }
        Ok(())
    }

    fn showdown(&self, hero: usize, reach: &[f32], all: Sums, mut emit: impl FnMut(usize, Mass)) {
        let mut weaker = Sums::EMPTY;
        let mut rest = &self.hands[..];
        for &count in &self.tier_sizes {
            let (tier, tail) = rest.split_at(count as usize);
            rest = tail;
            let mut through = weaker;
            for h in tier {
                through.add(h.cards, h.weight(1 - hero, reach));
            }
            for h in tier {
                if h.row[hero] != ABSENT {
                    let same = h.weight(1 - hero, reach);
                    let win = weaker.available(h.cards, 0.);
                    let unbeaten = through.available(h.cards, same);
                    emit(
                        h.row[hero] as usize,
                        Mass {
                            win,
                            tie: unbeaten - win,
                            loss: all.available(h.cards, same) - unbeaten,
                        },
                    );
                }
            }
            weaker = through;
        }
    }
}

impl Hand {
    fn weight(&self, side: usize, reach: &[f32]) -> f64 {
        f64::from(reach.get(self.row[side] as usize).copied().unwrap_or(0.))
    }
}

#[derive(Clone, Copy)]
struct Sums {
    total: f64,
    blocked: [f64; 52],
}

impl Sums {
    const EMPTY: Self = Self {
        total: 0.,
        blocked: [0.; 52],
    };

    fn add(&mut self, cards: [Card; 2], w: f64) {
        self.total += w;
        for c in cards {
            self.blocked[c as usize] += w;
        }
    }

    fn available(&self, [a, b]: [Card; 2], same: f64) -> f64 {
        // Only the identical combo appears in both card sums.
        self.total - self.blocked[a as usize] - self.blocked[b as usize] + same
    }
}
