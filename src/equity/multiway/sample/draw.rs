use super::{Abort, SEATS, Table};
use chop_solver::{cards::Card, range::Combo};

// SplitMix64 for simulation only. Each proposal owns 256 consecutive
// outputs, enough for (9 hands + 5 board cards) * 16 attempts per draw.
pub(crate) struct Stream(u64);

impl Stream {
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;

    pub(crate) fn new(seed: u64, proposal: u64) -> Self {
        Self(seed.wrapping_add((proposal * 256).wrapping_mul(Self::STEP)))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(Self::STEP);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    fn below(&mut self, n: u64) -> Result<u64, Abort> {
        self.bounded(n, 16)
    }

    pub(crate) fn bounded(&mut self, n: u64, attempts: usize) -> Result<u64, Abort> {
        if n == 1 {
            return Ok(0);
        }
        // Discard the short interval so each remainder has the same count.
        let skip = n.wrapping_neg() % n;
        for _ in 0..attempts {
            let x = self.next();
            if x >= skip {
                return Ok(x % n);
            }
        }
        Err(Abort::RetryLimit)
    }
}

struct Range {
    seat: usize,
    ends: Vec<(u64, [Card; 2])>,
    total: u64,
}

pub(crate) struct Sampler {
    ranges: Vec<Range>,
    board: [Card; 5],
    known: usize,
    deck: u64,
}

impl Sampler {
    // Each proposal consumes one disjoint block of 256 stream positions.
    pub(crate) const END: u64 = 1 << 56;

    /// Uniform ordered sample without replacement. The retry budget keeps even
    /// the longest successful shuffle inside this proposal's 256 outputs.
    pub(crate) fn uniform<const N: usize>(
        seed: u64,
        proposal: u64,
    ) -> Result<[Card; N], &'static str> {
        const { assert!(N > 0 && N <= 52) }
        if proposal >= Self::END {
            return Err("uniform draw exceeds the proposal stream");
        }
        let mut rng = Stream::new(seed, proposal);
        let mut deck: [Card; 52] = std::array::from_fn(|i| i as Card);
        let mut cards = [0; N];
        for (i, card) in cards.iter_mut().enumerate() {
            let n = 52 - i;
            let j = rng
                .bounded(n as u64, 256 / N)
                .map_err(|_| "uniform draw retry limit reached")? as usize;
            *card = deck[j];
            deck[j] = deck[n - 1];
        }
        Ok(cards)
    }

    pub(crate) fn preflop(texts: &[&str]) -> Result<(Self, Vec<Vec<Combo>>), String> {
        let table = Table::parse("", texts)?;
        Ok((Self::new(&table, texts)?, table.ranges))
    }

    // Construct exact ticket tables without serializing the proposal.
    pub(crate) fn weighted_preflop(ranges: &[Vec<(u16, f32)>]) -> Result<Self, String> {
        use chop_solver::equity::{COMBOS, combo_cards};
        if !(2..=SEATS).contains(&ranges.len()) {
            return Err("Choose 2–9 seats.".into());
        }
        let mut hands = Vec::with_capacity(ranges.len());
        for r in ranges {
            if r.len() != COMBOS
                || r.iter()
                    .any(|&(i, w)| i as usize >= COMBOS || !(w > 0. && w <= 1.))
            {
                return Err("Expected a positive weight for every starting hand.".into());
            }
            hands.push(
                r.iter()
                    .map(|&(i, weight)| Combo {
                        cards: combo_cards(i as usize),
                        weight,
                    })
                    .collect(),
            );
        }
        Self::tickets(&Table {
            board: vec![],
            ranges: hands,
        })
    }

    /// Draw all seats, including folders, with all public cards already removed.
    /// Each remaining physical combo enters a seat's table at most once.
    pub(crate) fn on_board(
        board: &[Card],
        seats: usize,
        mut weight: impl FnMut(usize, u16) -> f32,
    ) -> Result<Self, String> {
        use chop_solver::equity::{COMBOS, combo_cards};
        if !(2..=SEATS).contains(&seats)
            || !(3..=5).contains(&board.len())
            || board
                .iter()
                .enumerate()
                .any(|(i, &c)| c >= 52 || board[..i].contains(&c))
        {
            return Err("Check the seat count and the board cards.".into());
        }
        let mut ranges = Vec::with_capacity(seats);
        for s in 0..seats {
            let mut hands = Vec::new();
            for id in 0..COMBOS {
                let cards = combo_cards(id);
                if cards.iter().any(|c| board.contains(c)) {
                    continue;
                }
                let w = weight(s, id as u16);
                if !(0. ..=1.).contains(&w) {
                    return Err("The hand weights must be between zero and one.".into());
                }
                if w > 0. {
                    hands.push(Combo { cards, weight: w });
                }
            }
            if hands.is_empty() {
                return Err(format!("No hands at seat {} can reach this board.", s + 1));
            }
            ranges.push(hands);
        }
        Self::tickets(&Table {
            board: board.into(),
            ranges,
        })
    }

    pub(super) fn new(table: &Table, texts: &[&str]) -> Result<Self, String> {
        for (seat, text) in texts.iter().enumerate() {
            // The native parser drops zeroes. Detect nonzero literals rounded to zero.
            for weight in text
                .split(',')
                .filter_map(|t| t.split_once(':').map(|(_, w)| w.trim()))
            {
                if weight.parse::<f32>() == Ok(0.)
                    && weight
                        .bytes()
                        .take_while(|b| !matches!(b, b'e' | b'E'))
                        .any(|b| matches!(b, b'1'..=b'9'))
                {
                    return Err(format!(
                        "A weight in seat {} rounds to zero. Increase it or remove the hand.",
                        seat + 1
                    ));
                }
            }
        }
        Self::tickets(table)
    }

    fn tickets(table: &Table) -> Result<Self, String> {
        let mut ranges = Vec::new();
        for (seat, combos) in table.ranges.iter().enumerate() {
            // f32 weights are dyadic. A shared power of two gives exact
            // integer tickets (at most 149 doublings across the entire seat).
            let mut scale = 1.;
            for c in combos {
                while (f64::from(c.weight) * scale).fract() != 0. {
                    scale *= 2.;
                }
            }
            let mut total = 0_u64;
            let mut ends = Vec::with_capacity(combos.len());
            for c in combos {
                let tickets = (f64::from(c.weight) * scale) as u64;
                // Keep the probability of a retry below 1/16 on each draw.
                total = total
                    .checked_add(tickets)
                    .filter(|&n| n <= 1 << 60)
                    .ok_or_else(|| format!(
                        "Seat {} has weights too far apart to sample. Use simpler weights or try exact equity.",
                        seat + 1
                    ))?;
                ends.push((total, c.cards));
            }
            ranges.push(Range { seat, ends, total });
        }
        ranges.sort_unstable_by_key(|r| (r.ends.len(), r.seat));
        let mut board = [0; 5];
        let known = table.board.len();
        board[..known].copy_from_slice(&table.board);
        let mut deck = (1u64 << 52) - 1;
        for &c in &table.board {
            deck ^= 1 << c;
        }
        Ok(Self {
            ranges,
            board,
            known,
            deck,
        })
    }

    // None rejects the entire proposal. Never redraw only a blocked seat.
    pub(crate) fn draw<T>(
        &self,
        seed: u64,
        proposal: u64,
        score: impl FnOnce([Card; 5], &[[Card; 2]]) -> T,
    ) -> Result<Option<T>, Abort> {
        debug_assert!(proposal < Self::END);
        let mut rng = Stream::new(seed, proposal);
        let mut hands = [[0; 2]; SEATS];
        let mut deck = self.deck;
        for r in &self.ranges {
            let ticket = rng.below(r.total)?;
            let i = r.ends.partition_point(|&(end, _)| end <= ticket);
            let [a, b] = r.ends[i].1;
            let mask = (1 << a) | (1 << b);
            if deck & mask != mask {
                return Ok(None);
            }
            deck ^= mask;
            hands[r.seat] = [a, b];
        }
        let mut board = self.board;
        for c in &mut board[self.known..] {
            // Pick a uniform set bit and remove that card before drawing again.
            let mut bits = deck;
            for _ in 0..rng.below(u64::from(deck.count_ones()))? {
                bits &= bits - 1;
            }
            *c = bits.trailing_zeros() as Card;
            deck ^= 1 << *c;
        }
        Ok(Some(score(board, &hands[..self.ranges.len()])))
    }
}
