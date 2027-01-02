//! Card removal after the turn. A folded hand changes the odds of both
//! the remaining private hands and the river. Weights are physical hands
//! in the same 1,326-row order as `chop_solver::equity::combo_index`.

mod four;
use super::{Card, combo_index};
pub use four::{FourFolds, IndexedPairs, Removal, RiverIndex};

const N: usize = 48;
type Row = [f64; N];
type Matrix = [Row; N];
const fn choose(n: usize, k: usize) -> usize {
    let mut i = 0;
    let mut v = 1;
    while i < k {
        if i >= n {
            return 0;
        }
        v = v * (n - i) / (1 + i);
        i += 1;
    }
    v
}
#[inline(always)]
fn duo(a: usize, b: usize) -> usize {
    choose(a.max(b), 2) + a.min(b)
}
#[inline(always)]
fn tri(a: usize, b: usize, c: usize) -> usize {
    let lo = a.min(b).min(c);
    let hi = a.max(b).max(c);
    lo + choose(a + b + c - lo - hi, 2) + choose(hi, 3)
}

#[derive(Clone, PartialEq, Eq)]
struct Deck {
    cards: [Card; N],
    ids: [u8; 52],
}
impl Deck {
    fn new(board: [Card; 4]) -> Result<Self, &'static str> {
        let mut cards = [0; N];
        let mut ids = [u8::MAX; 52];
        let mut n = 0;
        for c in 0..52u8 {
            if !board.contains(&c) {
                *cards
                    .get_mut(n)
                    .ok_or("Use four different turn board cards.")? = c;
                ids[c as usize] = n as u8;
                n += 1;
            }
        }
        Ok(Self { cards, ids })
    }

    fn indices<const K: usize>(&self, cards: &[Card]) -> Result<[usize; K], &'static str> {
        if cards.len() > K {
            return Err("Too many cards for this query.");
        }
        let mut out = [0; K];
        for (i, &c) in cards.iter().enumerate() {
            let Some(&v) = self.ids.get(c as usize).filter(|&&v| v != u8::MAX) else {
                return Err("Use cards outside the board.");
            };
            if out[..i].contains(&(v as usize)) {
                return Err("Use different cards.");
            }
            out[i] = v as usize;
        }
        Ok(out)
    }

    fn weights(&self, w: &[f64]) -> Result<Box<Matrix>, &'static str> {
        if w.len() != 1326 || w.iter().any(|p| !p.is_finite() || *p < 0.) {
            return Err("Use 1,326 finite nonnegative weights per folded seat.");
        }
        let mut m = Box::new([[0.; N]; N]);
        let mut sum = 0.;
        for (j, &b) in self.cards.iter().enumerate() {
            for (i, &a) in self.cards[..j].iter().enumerate() {
                let mass = w[combo_index(a, b)];
                m[i][j] = mass;
                sum += mass;
            }
        }
        if !sum.is_normal() {
            return Err("A folded range has no usable weight off this board.");
        }
        for row in m.iter_mut() {
            for x in row {
                *x /= sum;
            }
        }
        Ok(m)
    }
}

/// The chance of particular cards among two folded hands, conditional
/// on the public board and the hands being disjoint. About 7 MiB.
/// Store one row per unordered triple so adding a fourth card is a
/// contiguous scan. A union of four admits six assignments to the seats.
pub struct TwoFolds {
    deck: Deck,
    total: f64,
    one: Row,
    two: Box<Matrix>,
    three: Vec<Row>,
    four: Vec<Row>,
}

impl TwoFolds {
    /// Ignore blocked pairs before normalizing each seat independently.
    pub fn new(board: [Card; 4], ranges: [&[f64]; 2]) -> Result<Self, &'static str> {
        let deck = Deck::new(board)?;
        let x = deck.weights(ranges[0])?;
        let y = deck.weights(ranges[1])?;
        let mut s = Self {
            deck,
            total: 0.,
            one: [0.; N],
            two: Box::new([[0.; N]; N]),
            three: vec![[0.; N]; choose(N, 2)],
            four: vec![[0.; N]; choose(N, 3)],
        };
        for d in 3..N {
            for c in 2..d {
                for b in 1..c {
                    for a in 0..b {
                        let w = x[a][b] * y[c][d]
                            + x[a][c] * y[b][d]
                            + x[a][d] * y[b][c]
                            + y[a][b] * x[c][d]
                            + y[a][c] * x[b][d]
                            + y[a][d] * x[b][c];
                        s.four[tri(a, b, c)][d] = w;
                        s.four[tri(a, b, d)][c] = w;
                        s.four[tri(a, c, d)][b] = w;
                        s.four[tri(b, c, d)][a] = w;
                    }
                }
            }
        }
        for c in 2..N {
            for b in 1..c {
                for a in 0..b {
                    let count = s.four[tri(a, b, c)].iter().sum::<f64>();
                    s.three[duo(a, b)][c] = count;
                    s.three[duo(a, c)][b] = count;
                    s.three[duo(b, c)][a] = count;
                }
            }
        }
        for b in 1..N {
            for a in 0..b {
                let count = s.three[duo(a, b)].iter().sum::<f64>() / 2.;
                s.two[a][b] = count;
                s.two[b][a] = count;
            }
        }
        for (single, list) in s.one.iter_mut().zip(s.two.iter()) {
            *single = list.iter().sum::<f64>() / 3.;
        }
        s.total = s.one.iter().sum::<f64>() / 4.;
        if !s.total.is_normal() {
            return Err("The folded hands cannot be dealt together.");
        }
        Ok(s)
    }

    /// Probability that all supplied cards are held by the two seats
    /// together. The caller has not conditioned on any live hand yet.
    pub fn held(&self, cards: &[Card]) -> Result<f64, &'static str> {
        let [a, b, c, d] = self.deck.indices(cards)?;
        let mass = match cards.len() {
            0 => self.total,
            1 => self.one[a],
            2 => self.two[a][b],
            3 => self.three[duo(a, b)][c],
            _ => self.four[tri(a, b, c)][d],
        };
        Ok((mass / self.total).min(1.))
    }

    /// Probability that independent draws after board removal are disjoint.
    pub fn compatible(&self) -> f64 {
        self.total.min(1.)
    }
}
