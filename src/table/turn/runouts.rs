use super::{AtomicBool, Card, Chance, Ordering, ThreadPool};
use crate::table::deals::bunching::{IndexedPairs, RiverIndex};
use crate::table::deals::rank_on_board;
use rayon::prelude::*;
use std::sync::Arc;

/// Hands run from weakest to strongest for each river. The opponent
/// hands below `win` lose, those up to (excluding) `tie` split.
#[derive(Clone, Copy)]
pub(super) struct Entry {
    pub index: usize,
    pub win: usize,
    pub tie: usize,
}

pub(super) enum Weights {
    Disjoint(f64),
    Joint([Arc<Vec<f64>>; 2]),
    Indexed(IndexedPairs, f64),
}

/// Row-major removal weights for each perspective. When the two sets
/// of possible hands coincide, both views share one symmetric matrix.
/// Multiply by both players' range weights to get joint probability.
pub(super) struct River {
    pub card: Card,
    pub order: [Vec<Entry>; 2],
    pub weights: Weights,
}

impl River {
    /// Materialize a single row as it is read, for queries and checkdowns.
    pub(super) fn row<'a>(
        &'a self,
        side: usize,
        i: usize,
        hands: [&'a [super::Hand]; 2],
    ) -> impl Iterator<Item = f64> + 'a {
        let h = &hands[0][self.order[side][i].index];
        let other = &self.order[1 - side];
        other
            .iter()
            .enumerate()
            .map(move |(j, k)| match &self.weights {
                Weights::Disjoint(scale) => {
                    if h.together(&hands[1][k.index]).is_some() {
                        *scale
                    } else {
                        0.
                    }
                }
                Weights::Joint(data) => data[side][i * other.len() + j],
                Weights::Indexed(data, scale) => {
                    data.weight(side, i, j).expect("aligned range") * scale
                }
            })
    }
}

fn reserve(n: usize) -> Result<Vec<f64>, &'static str> {
    let mut data = Vec::new();
    data.try_reserve_exact(n)
        .map_err(|_| "Could not reserve the river matrix.")?;
    data.resize(n, 0.);
    Ok(data)
}

impl Chance {
    fn cards(&self) -> impl Iterator<Item = Card> + '_ {
        (0..52).filter(|c| !self.board.contains(c))
    }
    fn symmetric(&self) -> bool {
        let [x, y] = self.hands();
        x.iter().map(|h| h.combo).eq(y.iter().map(|h| h.combo))
    }

    /// Actual f64 matrix payload across all 48 river possibilities.
    pub fn matrix_bytes(&self) -> usize {
        if matches!(self.folded, super::Folded::None(_)) {
            return 0;
        }
        let count = self
            .cards()
            .map(|c| {
                let [a, b] = self
                    .hands()
                    .map(|r| r.iter().filter(|h| !h.cards.contains(&c)).count());
                a * b
            })
            .sum::<usize>();
        count * size_of::<f64>() * if self.symmetric() { 1 } else { 2 }
    }

    // Each of these private pairs is legal for exactly 46 river cards.
    pub(super) fn index_bytes(&self) -> usize {
        46 * self.hands().iter().map(|h| h.len()).sum::<usize>() * size_of::<u16>()
    }

    fn river(
        &self,
        card: Card,
        same: bool,
        indexed: Option<&RiverIndex>,
        stop: &AtomicBool,
    ) -> Result<Option<River>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let [a, b, c, d] = self.board;
        let rank = rank_on_board(&[a, b, c, d, card]);
        let sorted = self.hands().map(|row| {
            let mut list: Vec<_> = row
                .iter()
                .enumerate()
                .filter(|(_, h)| !h.cards.contains(&card))
                .map(|(i, h)| (rank(h.cards), i))
                .collect();
            list.sort_unstable();
            list
        });
        let order: [Vec<Entry>; 2] = std::array::from_fn(|s| {
            let opp = &sorted[1 - s];
            sorted[s]
                .iter()
                .map(|&(r, index)| Entry {
                    index,
                    win: opp.partition_point(|&(v, _)| v < r),
                    tie: opp.partition_point(|&(v, _)| v <= r),
                })
                .collect()
        });
        if matches!(self.folded, super::Folded::None(_)) {
            return Ok(Some(River {
                card,
                order,
                weights: Weights::Disjoint(1. / (self.folded.count_left() * self.total)),
            }));
        }
        if let Some(shared) = indexed {
            let super::Folded::Four(removal) = &self.folded else {
                unreachable!()
            };
            let hands = std::array::from_fn(|s: usize| {
                order[s].iter().map(move |e| self.hands[s][e.index].cards)
            });
            let weights = Weights::Indexed(
                shared.order(removal, card, hands)?,
                1. / (self.folded.count_left() * self.total),
            );
            return Ok(Some(River {
                card,
                order,
                weights,
            }));
        }
        let [x, y] = &order;
        let (m, n) = (x.len(), y.len());
        let mut left = reserve(m * n)?;
        let mut right = reserve(if same { 0 } else { m * n })?;
        let scale = 1. / (self.folded.count_left() * self.total);
        for (i, h) in x.iter().enumerate() {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let a = &self.hands[0][h.index];
            for (j, k) in y[..if same { i } else { n }].iter().enumerate() {
                let b = &self.hands[1][k.index];
                if let Some([v, w, t, u]) = a.together(b) {
                    let p = self.folded.free(&[v, w, t, u, card])? * scale;
                    left[i * n + j] = p;
                    if same {
                        left[j * m + i] = p;
                    } else {
                        right[j * m + i] = p;
                    }
                }
            }
        }
        let left = Arc::new(left);
        let right = if same {
            Arc::clone(&left)
        } else {
            Arc::new(right)
        };
        Ok(Some(River {
            card,
            order,
            weights: Weights::Joint([left, right]),
        }))
    }

    /// Enumerate all river cards once before training. The supplied limit
    /// covers the matrix payload. It is separate from learned strategies.
    pub fn runouts(
        self,
        limit: usize,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<Runouts>, &'static str> {
        if stop.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let bytes = self.matrix_bytes();
        if bytes > limit {
            return Err("Reduce the ranges or increase the river matrix budget.");
        }
        self.run(pool, stop, None)
    }
    pub(super) fn run(
        self,
        pool: &ThreadPool,
        stop: &AtomicBool,
        index: Option<&RiverIndex>,
    ) -> Result<Option<Runouts>, &'static str> {
        let same = self.symmetric();
        let cards: Vec<_> = self.cards().collect();
        let blocks = pool.install(|| {
            cards
                .into_par_iter()
                .map(|card| self.river(card, same, index, stop))
                .collect::<Result<Vec<_>, _>>()
        })?;
        let Some(rivers) = blocks.into_iter().collect::<Option<Vec<_>>>() else {
            return Ok(None);
        };
        let data = Runouts {
            chance: self,
            rivers,
            equity: Default::default(),
        };
        let Some(equity) = data.showdown(pool, stop)? else {
            return Ok(None);
        };
        Ok(Some(Runouts { equity, ..data }))
    }
}

/// The turn ranges and all river groups. No future choices are assumed
/// when ranking hands. The initial equity assumes no further betting.
pub struct Runouts {
    pub(super) chance: Chance,
    pub(super) rivers: Vec<River>,
    equity: [Vec<f64>; 2],
}

impl Runouts {
    pub fn chance(&self) -> &Chance {
        &self.chance
    }
    pub fn cards(&self) -> impl ExactSizeIterator<Item = Card> + '_ {
        self.rivers.iter().map(|r| r.card)
    }
    /// Showdown share per turn hand. A tie scores half for each player.
    /// The two arrays follow [Chance::hands].
    pub fn equity(&self) -> [&[f64]; 2] {
        self.equity.each_ref().map(Vec::as_slice)
    }

    fn showdown(
        &self,
        pool: &ThreadPool,
        stop: &AtomicBool,
    ) -> Result<Option<[Vec<f64>; 2]>, &'static str> {
        let hands = self.chance.hands();
        let zero = || hands.map(|row| vec![[0.; 2]; row.len()]);
        let parts = pool.install(|| {
            self.rivers
                .par_iter()
                .map(|r| {
                    if stop.load(Ordering::Relaxed) {
                        return None;
                    }
                    let mut price = zero();
                    let [x, y] = &r.order;
                    if let Weights::Disjoint(scale) = &r.weights {
                        for side in 0..2 {
                            let own = hands[side];
                            let other = hands[1 - side];
                            let weights: Vec<_> = other.iter().map(|h| [h.weight]).collect();
                            super::ranked::sweep(
                                &r.order[side],
                                &r.order[1 - side],
                                [own, other],
                                &weights,
                                self.chance.total,
                                |i, [[win], [tie], [loss]]| {
                                    let factor = own[i].weight * *scale;
                                    price[side][i] =
                                        [(win + tie + loss) * factor, (win + tie * 0.5) * factor];
                                },
                            );
                        }
                        return Some(price);
                    }
                    for (i, a) in x.iter().enumerate() {
                        let h = hands[0][a.index].weight;
                        for (j, (b, p)) in y.iter().zip(r.row(0, i, hands)).enumerate() {
                            let w = h * hands[1][b.index].weight * p;
                            let v = if j < a.win {
                                w
                            } else if j < a.tie {
                                w * 0.5
                            } else {
                                0.
                            };
                            price[0][a.index][0] += w;
                            price[0][a.index][1] += v;
                            price[1][b.index][0] += w;
                            price[1][b.index][1] += w - v;
                        }
                    }
                    Some(price)
                })
                .collect::<Vec<_>>()
        });
        let mut totals = zero();
        for block in parts {
            let Some(rows) = block else { return Ok(None) };
            for (t, v) in totals.iter_mut().flatten().zip(rows.into_iter().flatten()) {
                t[0] += v[0];
                t[1] += v[1];
            }
        }
        let mut equity = hands.map(|row| Vec::with_capacity(row.len()));
        for ((out, row), h) in equity.iter_mut().zip(totals).zip(hands) {
            for ([mass, sum], hand) in row.into_iter().zip(h) {
                if mass <= 0. || (mass / hand.probability - 1.).abs() > 1e-8 {
                    return Err("River weights do not recover the turn hand probabilities.");
                }
                out.push(sum / mass);
            }
        }
        Ok(Some(equity))
    }
}
