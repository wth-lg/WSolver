//! Sequential importance sampling for a public preflop line. After
//! every hand, the next player can draw only from the cards left.
//! Correct the changing normalizer as well as rounded ticket weights.

use super::{CLASSES, Reach, Sample};
use crate::{
    equity::multiway::sample::Stream,
    table::{MAX_SEATS, deals::sample::STREAM_END, heads_up::class_index},
};
use chop_solver::{
    cards::Card,
    equity::{COMBOS, combo_cards, combo_index},
};

const RETRY: &str = "Random draw limit reached. Choose another seed.";

struct Range {
    seat: usize,
    ends: [u64; COMBOS],
    single: [u64; 52],
    ratio: [f64; CLASSES],
    concentration: f64,
}

impl Range {
    fn new(seat: usize, row: &[f64; CLASSES]) -> Result<Self, &'static str> {
        let top = row.iter().copied().fold(0., f64::max);
        if !top.is_normal() {
            return Err("The requested line has no remaining range.");
        }
        let scaled = row.map(|w| w / top * (1 << 24) as f64);
        let q = scaled.map(|v| v.ceil().max(1.) as u64);
        let ratio = std::array::from_fn(|h| scaled[h] / q[h] as f64);
        let mut single = [0; 52];
        let mut sum = 0;
        let mut square = 0.;
        let ends = std::array::from_fn(|i| {
            let value = q[class_index(i).unwrap()];
            sum += value;
            square += (value as f64).powi(2);
            for c in combo_cards(i) {
                single[c as usize] += value;
            }
            sum
        });
        Ok(Self {
            seat,
            ends,
            single,
            ratio,
            concentration: square / (sum as f64).powi(2),
        })
    }

    fn tickets(&self, id: usize) -> u64 {
        self.ends[id] - if id > 0 { self.ends[id - 1] } else { 0 }
    }

    fn total(&self) -> u64 {
        self.ends[COMBOS - 1]
    }

    // Subtract each blocked pair exactly once, even if both cards
    // have already been dealt. Each term fits in 35 bits.
    fn legal(&self, blocked: &[Card]) -> u64 {
        let mut total = self.total();
        for (i, &c) in blocked.iter().enumerate() {
            let mut remove = self.single[c as usize];
            for &x in &blocked[..i] {
                remove -= self.tickets(combo_index(c, x));
            }
            total -= remove;
        }
        total
    }

    fn pick(&self, deck: u64, legal: u64, rng: &mut Stream) -> Result<usize, &'static str> {
        let free = |id| {
            let [a, b] = combo_cards(id);
            let mask = (1 << a) | (1 << b);
            deck & mask == mask
        };
        // Conditioning an unrestricted draw on being free and directly
        // drawing from the legal tickets have the same distribution.
        // Each seat consumes at most 4*3+4 outputs, the board at most
        // 5*16. This fits in the sampler's 256-output proposal interval.
        for _ in 0..4 {
            let t = rng.bounded(self.total(), 3).map_err(|_| RETRY)?;
            let id = self.ends.partition_point(|&end| end <= t);
            if free(id) {
                return Ok(id);
            }
        }
        let mut t = rng.bounded(legal, 4).map_err(|_| RETRY)?;
        for id in 0..COMBOS {
            if free(id) {
                let width = self.tickets(id);
                if t < width {
                    return Ok(id);
                }
                t -= width;
            }
        }
        Err("The legal ticket count disagrees with card removal.")
    }
}

/// Prepared for repeated independent draws on an immutable line.
pub struct Direct(Vec<Range>);

/// Inspect a weighted assignment separately from training. Only the
/// acting player's private class is passed to the preflop policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assignment {
    pub deal: Sample,
    pub board: [Card; 5],
    pub weight: f64,
}

impl Reach {
    /// Narrower ranges go first. This order depends on the input
    /// weights alone, never on the hands or board about to be drawn.
    pub fn direct(&self) -> Result<Direct, &'static str> {
        let mut rows = self
            .weights
            .iter()
            .enumerate()
            .map(|(s, row)| Range::new(s, row))
            .collect::<Result<Vec<_>, _>>()?;
        rows.sort_by(|a, b| b.concentration.total_cmp(&a.concentration));
        Ok(Direct(rows))
    }
}

impl Direct {
    /// Sampling order. Final hands and strengths always use seat order.
    pub fn order(&self) -> impl ExactSizeIterator<Item = usize> + '_ {
        self.0.iter().map(|r| r.seat)
    }

    /// Use a fresh proposal index on each draw. Weight every estimate
    /// by the returned factor and normalize means by the sum of factors.
    pub fn draw(&self, seed: u64, proposal: u64) -> Result<Assignment, &'static str> {
        self.assign(seed, proposal, None)
    }

    /// Fix one physical pair before sampling anyone else. The returned
    /// factor accounts for all *other* seats and their collisions with
    /// this pair. For a range average, include the known hand's original
    /// reach separately. This also supports queries about a folded seat.
    pub fn given(
        &self,
        seed: u64,
        proposal: u64,
        seat: usize,
        combo: u16,
    ) -> Result<Assignment, &'static str> {
        if seat >= self.0.len() || usize::from(combo) >= COMBOS {
            return Err("Choose a seat at the table and a legal private hand.");
        }
        self.assign(
            seed,
            proposal,
            Some((seat, combo_cards(usize::from(combo)))),
        )
    }

    fn assign(
        &self,
        seed: u64,
        proposal: u64,
        fixed: Option<(usize, [Card; 2])>,
    ) -> Result<Assignment, &'static str> {
        if proposal >= STREAM_END {
            return Err("Choose a proposal in the sampling stream.");
        }
        let mut rng = Stream::new(seed, proposal);
        let mut deck = (1u64 << 52) - 1;
        let mut taken = [0; 2 * MAX_SEATS];
        let mut hands = [[0; 2]; MAX_SEATS];
        let mut weight = 1.;
        let mut used = 0;
        if let Some((seat, [a, b])) = fixed {
            hands[seat] = [a, b];
            taken[..2].copy_from_slice(&[a, b]);
            used = 2;
            deck ^= (1 << a) | (1 << b);
        }
        for r in &self.0 {
            if fixed.is_some_and(|(s, _)| s == r.seat) {
                continue;
            }
            let legal = r.legal(&taken[..used]);
            let id = r.pick(deck, legal, &mut rng)?;
            let [a, b] = combo_cards(id);
            deck ^= (1 << a) | (1 << b);
            taken[used] = a;
            taken[used + 1] = b;
            used += 2;
            hands[r.seat] = [a, b];
            // Proposal q(h)/legal. Target is proportional to the
            // original p(h). ratio=p/q in common per-seat units.
            weight *= r.ratio[class_index(id).unwrap()] * (legal as f64 / r.total() as f64);
        }
        if !weight.is_normal() {
            return Err("The combined range weights are too small. Shorten the line.");
        }
        let mut board = [0; 5];
        for c in &mut board {
            let mut bits = deck;
            let k = rng
                .bounded(u64::from(deck.count_ones()), 16)
                .map_err(|_| RETRY)?;
            for _ in 0..k {
                bits &= bits - 1;
            }
            *c = bits.trailing_zeros() as Card;
            deck ^= 1 << *c;
        }
        let deal = Sample::score(board, &hands[..self.0.len()]);
        Ok(Assignment {
            deal,
            board,
            weight,
        })
    }
}
