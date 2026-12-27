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
    row: u16,
}

/// Rank each distinct combo once. Each seat has a compact sweep in strength
/// order and a mapping to the opposing row for the identical combo.
pub struct Plan {
    ranges: [Box<[Combo]>; 2],
    hands: [Box<[Hand]>; 2],
    mirror: [Box<[u16]>; 2],
    tier_sizes: Box<[[u16; 2]]>,
}

impl Plan {
    /// Parse a five-card board and two native ranges. Board cards and
    /// zero-weight combos drop out. A hand with no legal opponent stays in.
    pub fn new(board: &str, ranges: [&str; 2]) -> Result<Self, String> {
        if board.len() + ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
            return Err("river input exceeds 1 MiB".into());
        }
        Self::from_board(&parse_board(board)?, ranges)
    }

    pub(crate) fn from_board(board: &[Card], ranges: [&str; 2]) -> Result<Self, String> {
        let &[c, d, e, f, g] = board else {
            return Err("expected five river board cards".into());
        };
        let ranges = [
            parse_range(ranges[0], board)?,
            parse_range(ranges[1], board)?,
        ];
        let mut rows = [[ABSENT; 2]; COMBOS];
        for (side, range) in ranges.iter().enumerate() {
            for (i, combo) in range.iter().enumerate() {
                let [a, b] = combo.cards;
                rows[combo_index(a, b)][side] = i as u16;
            }
        }
        let mut ranked = Vec::new();
        for (i, row) in rows.into_iter().enumerate() {
            if row != [ABSENT; 2] {
                let [a, b] = combo_cards(i);
                ranked.push((evaluate(&[a, b, c, d, e, f, g]), [a, b], row));
            }
        }
        ranked.sort_unstable_by_key(|h| h.0);
        let mut hands = ranges.each_ref().map(|r| Vec::with_capacity(r.len()));
        let mut mirror = ranges.each_ref().map(|r| vec![ABSENT; r.len()]);
        let mut tier_sizes = Vec::new();
        for tier in ranked.chunk_by(|a, b| a.0 == b.0) {
            let mut counts = [0; 2];
            for &(_, cards, rows) in tier {
                for (seat, row) in rows.into_iter().enumerate() {
                    if row != ABSENT {
                        counts[seat] += 1;
                        hands[seat].push(Hand { cards, row });
                        mirror[seat][row as usize] = rows[1 - seat];
                    }
                }
            }
            tier_sizes.push(counts);
        }
        Ok(Self {
            ranges: ranges.map(Vec::into_boxed_slice),
            hands: hands.map(Vec::into_boxed_slice),
            mirror: mirror.map(Vec::into_boxed_slice),
            tier_sizes: tier_sizes.into_boxed_slice(),
        })
    }

    /// Reach and output slices follow this order, one element per combo.
    pub fn combos(&self) -> [&[Combo]; 2] {
        [&self.ranges[0], &self.ranges[1]]
    }

    /// Heap payload retained by this plan, excluding allocator overhead.
    pub fn heap_bytes(&self) -> usize {
        self.combos().into_iter().map(size_of_val).sum::<usize>()
            + self.hands.iter().map(|h| size_of_val(&**h)).sum::<usize>()
            + self.mirror.iter().map(|m| size_of_val(&**m)).sum::<usize>()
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
                for ((h, &row), value) in self.ranges[hero].iter().zip(&self.mirror[hero]).zip(out)
                {
                    let same = weights.get(row as usize).copied().unwrap_or(0.);
                    *value += payoff * all.available(h.cards, f64::from(same));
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
        mut run: impl FnMut(&[f32], &Sums, &mut [T]),
    ) -> Result<(), &'static str> {
        if hero > 1
            || out.len() != self.ranges[hero].len()
            || reach.len() != self.ranges[1 - hero].len()
        {
            return Err("expected a valid seat and one entry per combo");
        }
        // Nonnegative finite f32s are ordered by their bit patterns. A sign
        // bit, infinity or NaN makes the maximum invalid. Accept either zero.
        let (mut low, mut high) = (u32::MAX, 0);
        for &w in reach {
            let bits = w.to_bits();
            low = low.min(if w == 0. { u32::MAX } else { bits });
            high = high.max(if w == 0. { 0 } else { bits });
        }
        if high > f32::MAX.to_bits() {
            return Err("reach must be finite and nonnegative");
        }
        out.fill(T::default());
        if high == 0 {
            return Ok(());
        }
        let (low, high) = (low >> 23, high >> 23);
        let mut apply = |weights: &[f32]| {
            let all = Sums::from_reach(&self.ranges[1 - hero], weights);
            run(weights, &all, out);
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

    // Products of reported probabilities need more than f32 precision. Peel
    // off integer multiples of a common power of two so that even 1081 terms
    // fit exactly in 53 bits (42 + 11). Only combine bands after removal.
    // Each pass consumes at least 42 exponent steps or finishes with the
    // smallest subnormal unit. The caller supplies finite nonnegative reach.
    pub(crate) fn profile_masses(&self, hero: usize, reach: &[f64], out: &mut [Mass]) {
        let mut rest = [0.; COMBOS];
        rest[..reach.len()].copy_from_slice(reach);
        let mut band = [0.; COMBOS];
        let mut largest = reach.iter().copied().fold(0., f64::max);
        out.fill(Mass::default());
        while largest > 0. {
            let power = f64::from_bits(largest.to_bits() & (0x7ff << 52));
            let unit = (power * 2f64.powi(-41)).max(f64::from_bits(1));
            let mut all = Sums::EMPTY;
            largest = 0.;
            for ((h, w), part) in self.ranges[1 - hero].iter().zip(&mut rest).zip(&mut band) {
                *part = (*w / unit).trunc() * unit;
                *w -= *part;
                largest = largest.max(*w);
                all.add(h.cards, *part);
            }
            self.showdown(hero, &band, &all, |i, m| {
                out[i].win += m.win;
                out[i].tie += m.tie;
                out[i].loss += m.loss;
            });
        }
    }

    fn showdown(
        &self,
        hero: usize,
        reach: &[impl Copy + Into<f64>],
        all: &Sums,
        mut emit: impl FnMut(usize, Mass),
    ) {
        let mut through = Sums::EMPTY;
        let mut heroes = &self.hands[hero][..];
        let wins: &mut [f64] = if heroes.len() <= 52 {
            &mut [0.; 52]
        } else {
            &mut [0.; COMBOS]
        };
        let mut opponents = &self.hands[1 - hero][..];
        let mirror = &self.mirror[hero];
        for count in &self.tier_sizes {
            let (tier, tail) = heroes.split_at(count[hero] as usize);
            heroes = tail;
            let (other, tail) = opponents.split_at(count[1 - hero] as usize);
            opponents = tail;
            // Save only the current tier's wins before admitting ties.
            for (h, win) in tier.iter().zip(wins.iter_mut()) {
                *win = through.available(h.cards, 0.);
            }
            for h in other {
                through.add(h.cards, reach[h.row as usize].into());
            }
            for (h, &win) in tier.iter().zip(wins.iter()) {
                let i = h.row as usize;
                let same = reach
                    .get(mirror[i] as usize)
                    .copied()
                    .map_or(0., Into::into);
                let unbeaten = through.available(h.cards, same);
                emit(
                    i,
                    Mass {
                        win,
                        tie: unbeaten - win,
                        loss: all.available(h.cards, same) - unbeaten,
                    },
                );
            }
        }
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

    fn from_reach(range: &[Combo], weights: &[f32]) -> Self {
        let mut all = Self::EMPTY;
        if weights.len() < 52 {
            for (h, &w) in range.iter().zip(weights) {
                all.add(h.cards, f64::from(w));
            }
        } else {
            // Consecutive hands often share a card. Independent partial sums
            // avoid a chain of dependent updates to the same blocker.
            let mut lanes = [Self::EMPTY; 4];
            for (i, (h, &w)) in range.iter().zip(weights).enumerate() {
                lanes[i % 4].add(h.cards, f64::from(w));
            }
            for lane in &lanes {
                all.total += lane.total;
                for (sum, &v) in all.blocked.iter_mut().zip(&lane.blocked) {
                    *sum += v;
                }
            }
        }
        all
    }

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
