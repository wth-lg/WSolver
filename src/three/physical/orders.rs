use super::{Card, Cards, check};
use crate::table::deals::rank_on_board;
use rayon::prelude::*;
use std::sync::atomic::AtomicBool;

pub(super) const STACK: usize = 2 << 20;
const BLOCKED: u8 = ORDERS.len() as u8;
pub(super) const ORDERS: [[u8; 3]; 13] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [2, 0, 1],
    [1, 2, 0],
    [2, 1, 0],
    [0, 0, 1],
    [0, 1, 0],
    [1, 0, 0],
    [0, 1, 1],
    [1, 0, 1],
    [1, 1, 0],
    [0, 0, 0],
];

const fn compare(x: u32, y: u32) -> usize {
    (x > y) as usize + (x >= y) as usize
}

const fn key([a, b, c]: [u32; 3]) -> usize {
    9 * compare(a, b) + 3 * compare(a, c) + compare(b, c)
}

const CODE: [u8; 27] = {
    let mut map = [BLOCKED; 27];
    let mut index = 0;
    while index < ORDERS.len() {
        let [a, b, c] = ORDERS[index];
        map[key([a as u32, b as u32, c as u32])] = index as u8;
        index += 1;
    }
    map
};

/// Cache costs including the parsed cards. Excludes allocator and runtime
/// overhead. Quotes are available even if the full cache would not fit.
#[derive(Clone, Copy, Debug)]
pub struct RankCost {
    pub final_boards: usize,
    /// Board/deal codes for dense tables or reserved board/hand slots for rank scans.
    pub comparisons: usize,
    pub retained_bytes: usize,
    /// Includes the requested worker stacks and their evaluation scratch.
    pub build_bytes: usize,
}

/// Final relative strengths for every admitted private deal. An unreachable
/// board/deal pair takes one byte, just like any of the 13 weak orders.
pub struct Orders {
    pub(super) cards: Cards,
    pub(super) deals: Vec<[u16; 3]>,
    pub(super) codes: Vec<u8>,
    mass: f64,
}

impl Cards {
    pub(super) fn input_bytes(&self) -> usize {
        self.hands
            .iter()
            .map(|v| v.capacity() * size_of::<super::Combo>())
            .sum::<usize>()
            + self.root.capacity()
            + self.deck.capacity()
    }
    pub(super) fn final_board(&self, id: usize) -> super::Board {
        // Invert the triangular index using the lower card as the turn.
        let index = if self.root.len() == 3 {
            let mut high = 1;
            while high * (high + 1) / 2 <= id {
                high += 1;
            }
            let low = id - high * (high - 1) / 2;
            low * 48 + high - 1
        } else {
            id
        };
        let board = self.board(5, index).expect("complete board");
        debug_assert_eq!(board.showdown(), Some(id));
        board
    }

    pub fn rank_cost(&self, workers: usize) -> Result<RankCost, String> {
        if !(1..=32).contains(&workers) {
            return Err("use 1–32 ranking workers".into());
        }
        let final_boards = self.boards(5) / if self.root.len() == 3 { 2 } else { 1 };
        let comparisons = final_boards
            .checked_mul(self.triples)
            .ok_or("too many comparisons")?;
        let inputs = self.input_bytes();
        let threads = workers.min(final_boards);
        let scratch = if threads == 1 {
            size_of::<[[u32; 1176]; 3]>()
        } else {
            threads * STACK
        };
        let base = size_of::<Orders>() + inputs + scratch;
        let build_bytes = self
            .triples
            .checked_mul(size_of::<[u16; 3]>())
            .and_then(|n| n.checked_add(comparisons))
            .and_then(|n| n.checked_add(base))
            .ok_or("order cache too large")?;
        Ok(RankCost {
            final_boards,
            comparisons,
            retained_bytes: build_bytes - scratch,
            build_bytes,
        })
    }

    /// Compare each distinct final board once. This representation supports
    /// at most 500 million board/deal pairs and 1–8192 MiB including workers.
    pub fn rank(
        self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Orders, String> {
        check(cancel)?;
        let cost = self.rank_cost(workers)?;
        if !(1..=crate::MAX_SOLVE_MIB).contains(&memory_mib)
            || cost.build_bytes > memory_mib << 20
            || cost.comparisons > 500_000_000
        {
            return Err(format!(
                "{} board/deal pairs need {} MiB for ranking. Use up to 500 million pairs and 1–8192 MiB.",
                cost.comparisons,
                cost.build_bytes.div_ceil(1 << 20)
            ));
        }
        let mut deals = Vec::new();
        deals
            .try_reserve_exact(self.triples)
            .map_err(|_| "cannot allocate hand triples")?;
        let [a, b, c] = &self.hands;
        let mut mass = 0.;
        let mut error = 0.;
        for (i, x) in a.iter().enumerate() {
            for (j, y) in b.iter().enumerate() {
                check(cancel)?;
                if x.holds(y.cards[0]) || x.holds(y.cards[1]) {
                    continue;
                }
                let product = f64::from(x.weight) * f64::from(y.weight);
                for (k, z) in c.iter().enumerate() {
                    if z.cards.iter().any(|&v| x.holds(v) || y.holds(v)) {
                        continue;
                    }
                    let weight = product * f64::from(z.weight) - error;
                    let new = mass + weight;
                    error = (new - mass) - weight;
                    mass = new;
                    deals.push([i as u16, j as u16, k as u16]);
                }
            }
        }
        assert_eq!(deals.len(), self.triples);
        check(cancel)?;
        let mut codes = Vec::new();
        codes
            .try_reserve_exact(cost.comparisons)
            .map_err(|_| "cannot allocate showdown orders")?;
        codes.resize(cost.comparisons, 0);
        let threads = workers.min(cost.final_boards);
        let rank = |(id, out): (usize, &mut [u8])| self.rank_row(id, &deals, out, cancel);
        if threads == 1 {
            codes
                .chunks_mut(self.triples)
                .enumerate()
                .try_for_each(rank)?;
        } else {
            rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .stack_size(STACK)
                .build()
                .map_err(|e| e.to_string())?
                .install(|| {
                    codes
                        .par_chunks_mut(self.triples)
                        .enumerate()
                        .try_for_each(rank)
                })?;
        }
        Ok(Orders {
            cards: self,
            deals,
            codes,
            mass,
        })
    }

    fn rank_row(
        &self,
        id: usize,
        deals: &[[u16; 3]],
        out: &mut [u8],
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        check(cancel)?;
        let board = self.final_board(id);
        let evaluate = rank_on_board(board.cards());
        let mut ranks = [[u32::MAX; 1176]; 3];
        for (values, range) in ranks.iter_mut().zip(&self.hands) {
            for (rank, c) in values.iter_mut().zip(range) {
                if c.cards.iter().any(|v| board.cards().contains(v)) {
                    continue;
                }
                *rank = evaluate(c.cards);
            }
        }
        for (chunk, input) in out.chunks_mut(4096).zip(deals.chunks(4096)) {
            check(cancel)?;
            for (v, &[a, b, c]) in chunk.iter_mut().zip(input) {
                let scores = [
                    ranks[0][a as usize],
                    ranks[1][b as usize],
                    ranks[2][c as usize],
                ];
                *v = if scores.contains(&u32::MAX) {
                    BLOCKED
                } else {
                    CODE[key(scores)]
                };
            }
        }
        Ok(())
    }
}

impl Orders {
    pub fn cards(&self) -> &Cards {
        &self.cards
    }

    /// Sum of the products of the three range weights over legal triples.
    pub fn mass(&self) -> f64 {
        self.mass
    }

    /// Indices into [Cards::hands] in seat order, in lexicographic order.
    pub fn deals(&self) -> &[[u16; 3]] {
        &self.deals
    }

    /// Relative ranks (higher wins) or None for a bad index, blocked
    /// cards, incomplete board or a board from a different starting spot.
    pub fn order(&self, board: &[Card], deal: usize) -> Option<[u8; 3]> {
        let id = self.cards.lookup(board)?.showdown()?;
        let code = *self.row(id).get(deal)?;
        ORDERS.get(usize::from(code)).copied()
    }

    pub(super) fn row(&self, id: usize) -> &[u8] {
        let n = self.deals.len();
        &self.codes[id * n..(id + 1) * n]
    }
}
