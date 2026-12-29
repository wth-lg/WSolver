//! Heads-up counterfactual values in starting-range order, including dead rows.
//! Each update is linear and uses fixed stack buffers, with no heap allocation.
//! Showdown requires a river. Folds and compatible reach work on any postflop street.

use super::{COMBOS, Card, Combo, combo_cards, combo_index, evaluate, river::Terminal};

mod pair;

const NONE: u16 = u16::MAX;
const CARD_SLOTS: usize = 64;
const SMALL_BAND: usize = 128;

/// Signed changes for the seat passed to [Board::priced]. A fold has the
/// same value for every compatible opponent. Showdown is hero-relative.
///
/// For [tournament prices](crate::icm::postflop::holdem::Cache), read
/// `[hero].change` from each outcome. Use Greater, Equal, Less for OOP's
/// win, tie and loss. For IP use Less, Equal, Greater and IP's own changes.
#[derive(Clone, Copy, Debug)]
pub enum Payoff {
    Fold(f64),
    Showdown { win: f64, tie: f64, loss: f64 },
}

struct Hand {
    cards: [Card; 2],
    row: u16,
    twin: u16,
}

/// Immutable runout data shared by both seat orientations and all betting lines.
/// Keep the original ranges for interpreting rows. This plan owns only live
/// indices, their cards and the boundaries between equal-strength hands.
pub struct Board {
    lengths: [usize; 2],
    hands: [Box<[Hand]>; 2],
    tiers: Box<[[u16; 2]]>,
    river: bool,
}

pub(super) fn board_mask(board: &[Card]) -> Result<u64, &'static str> {
    if !(3..=5).contains(&board.len()) {
        return Err("expected three to five board cards");
    }
    let mut dead = 0u64;
    for &card in board {
        if card >= 52 || dead & (1 << card) != 0 {
            return Err("invalid or repeated board card");
        }
        dead |= 1 << card;
    }

    Ok(dead)
}

// Validate and index starting hands once for a batch of physical runouts.
pub(super) struct Rows {
    lengths: [usize; 2],
    by_combo: [[u16; 2]; COMBOS],
}

impl Rows {
    pub(super) fn new(ranges: [&[Combo]; 2]) -> Result<Self, &'static str> {
        let lengths = ranges.map(<[_]>::len);
        let mut rows = [[NONE; 2]; COMBOS];
        for (seat, range) in ranges.into_iter().enumerate() {
            if !(1..=COMBOS).contains(&range.len()) {
                return Err("expected 1 to 1326 hands per seat");
            }
            for (row, hand) in range.iter().enumerate() {
                let [a, b] = hand.cards;
                if a >= 52 || b >= 52 || a == b || !(0.0..=1.0).contains(&hand.weight) {
                    return Err("invalid hand or weight");
                }
                let slot = &mut rows[combo_index(a.min(b), a.max(b))][seat];
                if *slot != NONE {
                    return Err("repeated hand in range");
                }
                *slot = row as u16;
            }
        }

        Ok(Self {
            lengths,
            by_combo: rows,
        })
    }
}

impl Board {
    /// Supply three to five distinct public cards and two nonempty ranges
    /// with unique physical hands. Ranges may contain cards on this board.
    /// A runout that kills every deal is valid and has all-zero values.
    pub fn new(board: &[Card], ranges: [&[Combo]; 2]) -> Result<Self, &'static str> {
        Self::from_rows(board, &Rows::new(ranges)?)
    }

    pub(super) fn heap_bound(hands: usize, tiers: usize) -> usize {
        hands * size_of::<Hand>() + tiers * size_of::<[u16; 2]>()
    }

    pub(super) fn from_rows(board: &[Card], rows: &Rows) -> Result<Self, &'static str> {
        let dead = board_mask(board)?;
        let lengths = rows.lengths;
        let mut ranked = Vec::new();
        for (id, &pair) in rows.by_combo.iter().enumerate() {
            if pair == [NONE; 2] {
                continue;
            }
            let [a, b] = combo_cards(id);
            if dead & ((1 << a) | (1 << b)) != 0 {
                continue;
            }
            let strength = match *board {
                [c, d, e, f, g] => evaluate(&[a, b, c, d, e, f, g]),
                _ => 0,
            };
            ranked.push((strength, [a, b], pair));
        }
        if board.len() == 5 {
            // Distinct pairs with the same card sum cannot share a card.
            // Group them within ties to break chains of updates to one blocker.
            // Sums are exact within each reach band, so tie order is immaterial.
            ranked.sort_unstable_by_key(|&(strength, [a, b], _)| (strength, a + b));
        }
        let mut hands = lengths.map(Vec::with_capacity);
        let mut tiers = Vec::new();
        for group in ranked.chunk_by(|a, b| a.0 == b.0) {
            let mut sizes = [0; 2];
            for &(_, cards, pair) in group {
                for (seat, row) in pair.into_iter().enumerate() {
                    if row != NONE {
                        hands[seat].push(Hand {
                            cards,
                            row,
                            twin: pair[1 - seat],
                        });
                        sizes[seat] += 1;
                    }
                }
            }
            if board.len() == 5 {
                tiers.push(sizes);
            }
        }
        Ok(Self {
            lengths,
            hands: hands.map(Vec::into_boxed_slice),
            tiers: tiers.into_boxed_slice(),
            river: board.len() == 5,
        })
    }

    /// Retained heap payload. Add `size_of::<Board>()` for the plan itself.
    pub fn heap_bytes(&self) -> usize {
        self.hands.iter().map(|h| size_of_val(&**h)).sum::<usize>() + size_of_val(&*self.tiers)
    }

    /// Compact v2 reserves five sets of 52 card sums and one total each.
    /// Excludes local scalars, spills and caller I/O.
    pub const NORMAL_SCRATCH_BYTES: usize = 5 * 53 * size_of::<f64>();

    /// Maximum live stack buffer payload including the skewed-reach fallback.
    pub const SCRATCH_BYTES: usize = Self::NORMAL_SCRATCH_BYTES + size_of::<Band<COMBOS>>();

    /// Write the sum of compatible opponent reach at each starting hero row.
    /// This is the value of winning one chip by fold with nothing invested.
    pub fn compatible(
        &self,
        hero: usize,
        reach: &[f32],
        out: &mut [f32],
    ) -> Result<(), &'static str> {
        self.values(
            hero,
            reach,
            Terminal {
                folder: Some(hero ^ 1),
                ..Terminal::new(1., [0.; 2])
            },
            out,
        )
    }

    /// Write net chips relative to the starting street, including the hero's
    /// commitments as costs. Seat 0 is OOP. Supply finite nonnegative opponent
    /// reach in original order, replacing the parsed weights. No hero reach
    /// or normalization is applied. Board-blocked rows contribute zero on both sides.
    /// Pass the actual capped deduction in [`Terminal`]. Discard output on error.
    pub fn values(
        &self,
        hero: usize,
        reach: &[f32],
        terminal: Terminal,
        out: &mut [f32],
    ) -> Result<(), &'static str> {
        self.check(hero, reach, out.len(), terminal.folder.is_none())?;
        let pay = Pay::new(terminal, hero)?;
        let (lo, hi) = Self::reach_bounds(reach)?;
        self.sweep(hero, reach, pay, (lo, hi), out, |v| v as f32);
        if pay.chip_bound() * f64::from(f32::from_bits(hi)) * reach.len() as f64
            >= f64::from(f32::MAX)
            && out.iter().any(|v| !v.is_finite())
        {
            return Err("value exceeds f32 range");
        }
        Ok(())
    }

    /// The same player can fold or call on the river. Both leaves use the
    /// very same opponent reach. Reuse the call's compatible opponent mass
    /// before rounding either action. The two amounts paid can differ.
    pub(crate) fn fold_call(
        &self,
        hero: usize,
        reach: &[f32],
        fold: Terminal,
        call: Terminal,
        values: &mut [f32],
    ) -> Result<(), &'static str> {
        self.check(hero, reach, values.len() / 2, true)?;
        let (x, y) = values.split_at_mut(values.len() / 2);
        self.check(hero, reach, y.len(), true)?;
        let price = Pay::new(fold, hero)?;
        let paid = Pay::new(call, hero)?;
        let Some(lost) = price.fold else {
            return Err("expected a fold");
        };
        let (lo, hi) = Self::reach_bounds(reach)?;
        if hi == 0 || self.hands[1 - hero].is_empty() {
            values.fill(0.);
            return Ok(());
        }
        let span = (hi >> 23) - (lo >> 23);
        if span > 37
            || paid.fold.is_some()
            || paid.loss == 0.
            || price.chip_bound().max(paid.chip_bound())
                * f64::from(f32::from_bits(hi))
                * reach.len() as f64
                >= f64::from(f32::MAX)
        {
            self.values(hero, reach, fold, x)?;
            return self.values(hero, reach, call, y);
        }
        if x.len() != self.hands[hero].len() {
            x.fill(0.);
            if span <= 18 {
                y.fill(0.);
            }
        }
        if span <= 18 {
            self.run(hero, reach, paid, |i, v, available| {
                x[i] = (lost * available) as f32;
                y[i] = v as f32;
            });
        } else {
            // Match separate folds, including the sign of zero. Combine
            // the same high then low bands in f64 before the f32 cast.
            self.two_bands(
                hero,
                reach,
                paid,
                ((hi >> 23) - 18) << 23,
                y,
                (0., |i: usize, v: f64, available: [f64; 2]| {
                    x[i] = ((0. + lost * available[0]) + lost * available[1]) as f32;
                    v as f32
                }),
            );
        }
        Ok(())
    }

    /// Write unnormalized counterfactual values in the units of `payoff`.
    /// Reach and output follow [Self::values] in starting-hand order.
    /// Combine compatible reach and prices in f64, then round each final row
    /// once. Reject overflow and nonzero rows rounding to zero. Discard output
    /// on error. Use [Self::priced_f64] to inspect smaller or larger values.
    pub fn priced(
        &self,
        hero: usize,
        reach: &[f32],
        payoff: Payoff,
        out: &mut [f32],
    ) -> Result<(), &'static str> {
        let mut valid = true;
        self.priced_into(hero, reach, payoff, out, |v| {
            let x = v as f32;
            valid &= x.is_finite() && (x != 0. || v == 0.);
            x
        })?;
        if !valid {
            return Err("priced value outside f32 range");
        }
        Ok(())
    }

    /// Like [Self::priced] with f64 output and the same f32 opponent reach.
    /// Both routes require finite prices. Each nonzero price must survive
    /// multiplication by the smallest positive input weight in f64.
    pub fn priced_f64(
        &self,
        hero: usize,
        reach: &[f32],
        payoff: Payoff,
        out: &mut [f64],
    ) -> Result<(), &'static str> {
        self.priced_into(hero, reach, payoff, out, |v| v)?;
        if out.iter().any(|v| !v.is_finite()) {
            return Err("priced value outside f64 range");
        }
        Ok(())
    }

    fn priced_into<T: Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        payoff: Payoff,
        out: &mut [T],
        cast: impl FnMut(f64) -> T,
    ) -> Result<(), &'static str> {
        self.check(
            hero,
            reach,
            out.len(),
            matches!(payoff, Payoff::Showdown { .. }),
        )?;
        let (lo, hi) = Self::reach_bounds(reach)?;
        let pay = match payoff {
            Payoff::Fold(v) => Pay {
                win: v,
                tie: v,
                loss: v,
                fold: Some(v),
            },
            Payoff::Showdown { win, tie, loss } => Pay {
                win,
                tie,
                loss,
                fold: None,
            },
        };
        for price in [pay.win, pay.tie, pay.loss] {
            if !price.is_finite() {
                return Err("payoffs must be finite");
            }
            if hi != 0 && price != 0. && price * f64::from(f32::from_bits(lo)) == 0. {
                return Err("payoff times reach underflows f64");
            }
        }
        self.sweep(hero, reach, pay, (lo, hi), out, cast);
        Ok(())
    }

    fn check(
        &self,
        hero: usize,
        reach: &[f32],
        width: usize,
        showdown: bool,
    ) -> Result<(), &'static str> {
        if hero > 1 || reach.len() != self.lengths[1 - hero] || width != self.lengths[hero] {
            return Err("expected a valid seat and one entry per starting hand");
        }
        if showdown && !self.river {
            return Err("showdown requires five board cards");
        }
        Ok(())
    }

    fn reach_bounds(reach: &[f32]) -> Result<(u32, u32), &'static str> {
        // Both zeros are valid. Any other negative, NaN or infinity sorts
        // above the bit pattern of the largest finite positive weight.
        let mut lo = u32::MAX;
        let mut hi = 0;
        for &w in reach {
            let bits = if w == 0. { 0 } else { w.to_bits() };
            lo = lo.min(if bits == 0 { u32::MAX } else { bits });
            hi = hi.max(bits);
        }
        if hi > f32::MAX.to_bits() {
            return Err("reach must be finite and nonnegative");
        }
        Ok((lo, hi))
    }

    fn sweep<T: Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        pay: Pay,
        (lo, hi): (u32, u32),
        out: &mut [T],
        mut cast: impl FnMut(f64) -> T,
    ) {
        if hi == 0 || self.hands[1 - hero].is_empty() {
            out.fill(cast(0.));
            return;
        }
        // At most 1326 terms: 24 bits per f32 + 11 for additions leave
        // 18 exponent steps for exact inclusion-exclusion in a 53-bit sum.
        let span = (hi >> 23) - (lo >> 23);
        let single_band = span <= 18;
        if let Some(value) = pay.fold
            && value == 0.
        {
            // A zero payoff needs no blocker sums. Only live, single-band
            // products can be negative zero (bands add into positive zero).
            let live = &self.hands[hero];
            if single_band && live.len() == out.len() {
                out.fill(cast(value));
            } else {
                out.fill(cast(0.));
                if single_band && value.is_sign_negative() {
                    for h in live {
                        out[h.row as usize] = cast(-0.);
                    }
                }
            }
            return;
        }
        if single_band {
            self.single_band(hero, reach, pay, out, cast);
        } else if pay.fold.is_none() && span <= 37 {
            // The top 19 exponents leave at most 19 more below the pivot.
            self.two_bands(
                hero,
                reach,
                pay,
                ((hi >> 23) - 18) << 23,
                out,
                (cast(0.), |_, v, _| cast(v)),
            );
        } else if reach.len().max(out.len()) <= SMALL_BAND {
            // Short ranges only need to clear 1.5 KiB of scratch per skewed sweep.
            self.skewed::<SMALL_BAND, _>(hero, reach, pay, hi >> 23, out, cast);
        } else {
            self.skewed::<COMBOS, _>(hero, reach, pay, hi >> 23, out, cast);
        }
    }

    // Keep each band path's stack buffers out of the dispatcher's frame.
    #[inline(never)]
    fn single_band<T: Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        pay: Pay,
        out: &mut [T],
        mut cast: impl FnMut(f64) -> T,
    ) {
        if out.len() != self.hands[hero].len() {
            out.fill(cast(0.));
        }
        self.run(hero, reach, pay, |row, value, _| out[row] = cast(value));
    }

    #[inline(never)]
    fn skewed<const N: usize, T: Copy>(
        &self,
        hero: usize,
        reach: &[f32],
        pay: Pay,
        mut top: u32,
        out: &mut [T],
        mut cast: impl FnMut(f64) -> T,
    ) {
        // Skip empty exponent intervals, combining values before output conversion.
        let mut band = Band {
            weights: [0.; N],
            values: [0.; N],
        };
        loop {
            let mut next = 0;
            // Compare whole bit patterns so the same unsigned lanes also
            // find the next band. The upper bound excludes negative zero.
            let low = top.saturating_sub(18) << 23;
            let high = (top + 1) << 23;
            for (&w, slot) in reach.iter().zip(&mut band.weights) {
                let bits = w.to_bits();
                *slot = if (low..high).contains(&bits) { w } else { 0. };
                next = next.max(if bits < low { bits } else { 0 });
            }
            self.run(hero, &band.weights[..reach.len()], pay, |i, v, _| {
                band.values[i] += v
            });
            if next == 0 {
                break;
            }
            top = next >> 23;
        }
        for (slot, v) in out.iter_mut().zip(&band.values) {
            *slot = cast(*v);
        }
    }

    fn run(&self, hero: usize, reach: &[f32], pay: Pay, mut emit: impl FnMut(usize, f64, f64)) {
        let mut us = &self.hands[hero][..];
        let mut them = &self.hands[1 - hero][..];
        let mut all = Sums::default();
        // Only folds and paid losses need the full opponent mass.
        let total = if pay.fold.is_some() || pay.loss != 0. {
            all.accumulate(them, reach)
        } else {
            0.
        };
        if let Some(value) = pay.fold {
            for h in us {
                emit(
                    h.row as usize,
                    value * all.available(total, h, h.twin_mass(reach)),
                    0.,
                );
            }
            return;
        }

        let mut showdown = |h: &Hand, wins: f64, unbeaten: f64, twin: f64| {
            let available = if pay.loss == 0. {
                unbeaten
            } else {
                all.available(total, h, twin)
            };
            emit(
                h.row as usize,
                wins * pay.win + (unbeaten - wins) * pay.tie + (available - unbeaten) * pay.loss,
                available,
            );
        };
        // Below counts weaker opponents. Through also includes the current
        // tier, so only through and all need identical-hand correction.
        let mut below = Sums::default();
        let mut through = Sums::default();
        let mut through_total = 0.;
        for counts in &self.tiers {
            let (ours, rest) = us.split_at(counts[hero] as usize);
            us = rest;
            let (opps, rest) = them.split_at(counts[1 - hero] as usize);
            them = rest;
            let below_total = through_total;
            for h in opps {
                through_total += through.add(h, reach);
            }
            // Band sums are exact and weights nonnegative. An unchanged
            // total means no live ties or twins and no changed blockers.
            if through_total == below_total {
                for h in ours {
                    let wins = below.available(below_total, h, 0.);
                    showdown(h, wins, wins, 0.);
                }
                continue;
            }
            for h in ours {
                let twin = h.twin_mass(reach);
                let wins = below.available(below_total, h, 0.);
                let unbeaten = through.available(through_total, h, twin);
                showdown(h, wins, unbeaten, twin);
            }
            // Only these cards changed. Carry their totals into the next tier.
            for h in opps {
                for c in h.blockers() {
                    below.card[c] = through.card[c];
                }
            }
        }
    }
}

struct Band<const N: usize> {
    weights: [f32; N],
    values: [f64; N],
}

#[derive(Clone, Copy)]
struct Pay {
    win: f64,
    tie: f64,
    loss: f64,
    fold: Option<f64>,
}

impl Pay {
    fn new(t: Terminal, hero: usize) -> Result<Self, &'static str> {
        let pot = f64::from(t.pot);
        let own = f64::from(t.committed[hero]);
        let other = f64::from(t.committed[1 - hero]);
        let rake = f64::from(t.deduction);
        let total = pot + own + other;
        if !total.is_finite()
            || pot <= 0.
            || own < 0.
            || other < 0.
            || !(0.0..=total).contains(&rake)
            || t.folder.is_some_and(|i| i > 1)
        {
            return Err("invalid terminal");
        }
        let win = (pot - rake) + other;
        let tie = ((pot - rake) + (other - own)) * 0.5;
        let loss = -own;
        Ok(Self {
            win,
            tie,
            loss,
            fold: t.folder.map(|i| if i == hero { loss } else { win }),
        })
    }

    fn chip_bound(self) -> f64 {
        self.win.abs().max(-self.loss)
    }
}

impl Hand {
    // Rows validates 0..52. Padding to 64 lets the compiler prove both
    // indices in bounds without a branch for each blocker.
    fn blockers(&self) -> [usize; 2] {
        self.cards.map(|c| usize::from(c) & (CARD_SLOTS - 1))
    }

    fn twin_mass(&self, reach: &[f32]) -> f64 {
        // Select the address before loading so mixed overlaps can avoid a branch.
        f64::from(*reach.get(self.twin as usize).unwrap_or(&0.))
    }
}

#[derive(Clone, Copy)]
struct Sums {
    card: [f64; CARD_SLOTS],
}

const _: () = assert!(size_of::<[(Sums, f64); 4]>() <= Board::NORMAL_SCRATCH_BYTES);

impl Default for Sums {
    fn default() -> Self {
        Self {
            card: [0.; CARD_SLOTS],
        }
    }
}

impl Sums {
    #[inline(always)]
    fn accumulate(&mut self, them: &[Hand], reach: &[f32]) -> f64 {
        let mut total = 0.;
        if them.len() < 52 {
            for h in them {
                total += self.add(h, reach);
            }
        } else {
            // Four independent sums, including self. Within an exponent
            // band all additions are exact, so lane order is immaterial.
            let mut lanes = [Sums::default(); 3];
            let mut sums = [0.; 3];
            let (groups, tail) = them.as_chunks::<4>();
            for [a, b, c, d] in groups {
                total += self.add(a, reach);
                sums[0] += lanes[0].add(b, reach);
                sums[1] += lanes[1].add(c, reach);
                sums[2] += lanes[2].add(d, reach);
            }
            for h in tail {
                total += self.add(h, reach);
            }
            total += sums[0] + sums[1] + sums[2];
            // Merge each real card once. The remaining slots are padding.
            for (i, x) in self.card[..52].iter_mut().enumerate() {
                *x += lanes[0].card[i] + lanes[1].card[i] + lanes[2].card[i];
            }
        }
        total
    }

    // Return the weight so the caller can keep the running total in a register.
    fn add(&mut self, h: &Hand, reach: &[f32]) -> f64 {
        let w = f64::from(reach[h.row as usize]);
        if w == 0. {
            return 0.;
        }
        for c in h.blockers() {
            self.card[c] += w;
        }
        w
    }

    fn available(&self, total: f64, h: &Hand, twin: f64) -> f64 {
        // Identical hole cards intersect both blockers, always in the tie tier.
        // Both sums are exact within a band, even with the extra twin
        // (at most 1327 terms). Compute the two sides independently.
        let [a, b] = h.blockers();
        (total + twin) - (self.card[a] + self.card[b])
    }
}

#[test]
fn dead_rows_and_tiny_live_tie_keep_their_starting_indices() {
    use super::{parse_board, parse_range};
    let board = parse_board("AhKhQhJhTh").unwrap();
    let mut us = parse_range("ThTs,AcKd", &board[..4]).unwrap();
    let them = parse_range("ThTc,AcKd,AcKs,AdKc:1e-30", &board[..4]).unwrap();
    let reach: Vec<_> = them.iter().map(|h| h.weight).collect();
    us.sort_by_key(|h| !h.holds(board[4]));
    let plan = Board::new(&board, [&us, &them]).unwrap();
    let mut out = [1.; 2];
    plan.compatible(0, &reach, &mut out).unwrap();
    assert_eq!(out, [0., 1e-30]);
    plan.values(0, &reach, Terminal::new(8., [1e25; 2]), &mut out)
        .unwrap();
    assert_eq!(out, [0., 4e-30]);
}
