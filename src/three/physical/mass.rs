//! A weighted graph for each seat. A hand is an edge between its two cards.
//! This keeps the exclusion of two opposing hands independent of betting.
use super::{Card, Cards, check};
use std::sync::atomic::AtomicBool;

const N: usize = 52;
const ALL: u64 = (1 << N) - 1;

struct Sums {
    total: f64,
    card: [f64; N],
}

impl Sums {
    const ZERO: Self = Self {
        total: 0.,
        card: [0.; N],
    };
    fn add(&mut self, i: usize, j: usize, w: f64) {
        self.total += w;
        self.card[i] += w;
        self.card[j] += w;
    }

    fn except(&self, i: usize, j: usize, ij: f64) -> f64 {
        self.total - self.card[i] - self.card[j] + ij
    }
}

struct Range {
    sums: Sums,
    weight: Box<[[f64; N]]>,
    neighbors: [u64; N],
    count: usize,
}

impl Range {
    fn new() -> Self {
        Self {
            sums: Sums::ZERO,
            weight: vec![[0.; N]; N].into_boxed_slice(),
            neighbors: [0; N],
            count: 0,
        }
    }

    fn add(&mut self, i: usize, j: usize, w: f64) {
        debug_assert!(self.weight[i][j] == 0. && i != j);
        self.weight[i][j] = w;
        self.weight[j][i] = w;
        self.neighbors[i] |= 1 << j;
        self.neighbors[j] |= 1 << i;
        self.sums.add(i, j, w);
        self.count += 1;
    }

    fn available(&self, i: usize, j: usize) -> usize {
        self.count + usize::from(self.weight[i][j] > 0.)
            - self.neighbors[i].count_ones() as usize
            - self.neighbors[j].count_ones() as usize
    }

    // Sum only supported edges. In particular, do not model an impossible
    // hand as a tiny probability left over from subtracting near-equal sums.
    fn positive(&self, blocked: u64, price: impl Fn(usize, usize) -> f64) -> f64 {
        let mut left = ALL & !blocked;
        let mut sum = 0.;
        while left != 0 {
            let i = left.trailing_zeros() as usize;
            left &= left - 1;
            let mut right = self.neighbors[i] & left;
            while right != 0 {
                let j = right.trailing_zeros() as usize;
                right &= right - 1;
                sum += self.weight[i][j] * price(i, j);
            }
        }
        sum
    }

    fn avoid_four(&self, i: usize, j: usize, k: usize, l: usize) -> f64 {
        let p = &self.weight;
        let v = self.sums.except(i, j, p[i][j]) - self.sums.card[k] - self.sums.card[l]
            + p[i][k]
            + p[i][l]
            + p[j][k]
            + p[j][l]
            + p[k][l];
        if v > self.sums.total * 1e-3 {
            v
        } else {
            self.positive((1 << i) | (1 << j) | (1 << k) | (1 << l), |_, _| 1.)
        }
    }
}

// Each term of this dot product accounts for opponent conflicts on one
// card, after excluding the two hero cards. Treat i and j as zero.
fn conflicts(a: &Range, b: &Range, i: usize, j: usize) -> f64 {
    let (ai, aj, bi, bj) = (&a.weight[i], &a.weight[j], &b.weight[i], &b.weight[j]);
    let mut sums = [0.; 4];
    for base in (0..N).step_by(4) {
        for (k, s) in sums.iter_mut().enumerate() {
            let c = base + k;
            *s += (a.sums.card[c] - ai[c] - aj[c]) * (b.sums.card[c] - bi[c] - bj[c]);
        }
    }
    let off = |c: usize| (a.sums.card[c] - ai[j]) * (b.sums.card[c] - bi[j]);
    sums.iter().sum::<f64>() - off(i) - off(j)
}

fn joint(a: &Range, b: &Range, same: &Sums, hand: [Card; 2]) -> f64 {
    let [i, j] = hand.map(usize::from);
    let (na, nb) = (a.available(i, j), b.available(i, j));
    if na == 0 || nb == 0 {
        return 0.;
    }
    let (x, y) = (a.weight[i][j], b.weight[i][j]);
    let product = a.sums.except(i, j, x) * b.sums.except(i, j, y);
    // Identical opposing hands collide on both cards. Restore one copy.
    let v = product - conflicts(a, b, i, j) + same.except(i, j, x * y);
    // This threshold only changes the summation, never the admitted hands.
    if v > 1e-3 * a.sums.total * b.sums.total {
        return v;
    }
    let (small, other) = if na <= nb { (a, b) } else { (b, a) };
    small.positive((1 << i) | (1 << j), |k, l| other.avoid_four(i, j, k, l))
}

pub(super) struct Pool {
    ranges: [Range; 3],
    common: [Sums; 3],
}

impl Pool {
    pub(super) const MATRIX_BYTES: usize = std::mem::size_of::<[[f64; N]; N]>();
    pub(super) fn reset(&mut self) {
        for r in &mut self.ranges {
            r.weight.fill([0.; N]);
        }
        self.clear(std::iter::empty());
    }

    pub(super) fn new() -> Self {
        Self {
            ranges: std::array::from_fn(|_| Range::new()),
            common: [const { Sums::ZERO }; 3],
        }
    }
    pub(super) fn add(&mut self, seat: usize, cards: [Card; 2], w: f64) {
        if w == 0. {
            return;
        }
        let [i, j] = cards.map(usize::from);
        self.ranges[seat].add(i, j, w);
        for other in [(seat + 1) % 3, (seat + 2) % 3] {
            let other_weight = self.ranges[other].weight[i][j];
            if other_weight > 0. {
                self.common[3 - seat - other].add(i, j, other_weight * w);
            }
        }
    }
    pub(super) fn opponents(&self, seat: usize, hand: [Card; 2]) -> f64 {
        joint(
            &self.ranges[(seat + 1) % 3],
            &self.ranges[(seat + 2) % 3],
            &self.common[seat],
            hand,
        )
    }
}

impl Cards {
    /// For every seat and private hand, sum the products of the opposing
    /// reaches over all compatible deals on this board. Include folded
    /// blockers. A hand's own weight does not enter its result. An impossible
    /// holding returns zero. All arrays are in [Cards::hands] order.
    ///
    /// Uses three fixed 52 by 52 f64 tables (63.375 KiB combined) plus card
    /// totals. A query normally scans 52 cards. Ill-conditioned differences
    /// are recomputed with positive weights. Discard outputs on cancellation.
    pub fn opposing_mass(
        &self,
        board: &[Card],
        reach: [&[f64]; 3],
        mut out: [&mut [f64]; 3],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        self.lookup(board)
            .ok_or("use a legal board starting with the entered cards")?;
        let mask = board.iter().fold(0u64, |m, &c| m | (1 << c));
        let blocked = |[a, b]: [Card; 2]| mask & ((1 << a) | (1 << b)) != 0;
        let mut pool = Pool::new();
        for (seat, hands) in self.hands.iter().enumerate() {
            if reach[seat].len() != hands.len()
                || out[seat].len() != hands.len()
                || reach[seat].iter().any(|p| !(0.0..=1.0).contains(p))
            {
                return Err("use one finite reach in 0–1 and one output per starting hand".into());
            }
            for (h, &w) in hands.iter().zip(reach[seat]) {
                if !blocked(h.cards) {
                    pool.add(seat, h.cards, w);
                }
            }
        }
        for (seat, result) in out.iter_mut().enumerate() {
            for (h, value) in self.hands[seat].iter().zip(result.iter_mut()) {
                check(cancel)?;
                *value = if blocked(h.cards) {
                    0.
                } else {
                    pool.opponents(seat, h.cards)
                };
            }
        }
        Ok(())
    }
}

impl Pool {
    // Every member in the specified group has the same strength. All
    // insertions for a tie are undone together before the next strength.
    pub(super) fn clear(&mut self, cards: impl Iterator<Item = (usize, [Card; 2])>) {
        for (seat, h) in cards {
            let [i, j] = h.map(usize::from);
            let rows = &mut self.ranges[seat].weight;
            rows[i][j] = 0.;
            rows[j][i] = 0.;
        }
        for r in &mut self.ranges {
            r.count = 0;
            r.neighbors = [0; N];
            r.sums = Sums::ZERO;
        }
        self.common = [const { Sums::ZERO }; 3];
    }

    // All three pools see the same reach per card pair. A hand common
    // to two ranges lies in their more restrictive strength class. The
    // strictly weaker and tied groups are disjoint.
    pub(super) fn payoff(
        pools: [&Self; 3],
        seat: usize,
        h: [Card; 2],
        coeff: &[[f64; 3]; 3],
    ) -> f64 {
        let mut value = 0.;
        for (x, row) in coeff.iter().enumerate() {
            for (y, &price) in row.iter().enumerate() {
                if price == 0. {
                    continue;
                }
                let a = &pools[x].ranges[(seat + 1) % 3];
                let b = &pools[y].ranges[(seat + 2) % 3];
                let same = if x == 0 || y == 0 || x == y {
                    &pools[x.max(y)].common[seat]
                } else {
                    &Sums::ZERO
                };
                value += price * joint(a, b, same, h);
            }
        }
        value
    }
}
