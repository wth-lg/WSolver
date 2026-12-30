//! Deterministic draws for a local drill only.
use chop_solver::cards::Card;

#[derive(Clone)]
pub(crate) struct Random(pub u64);

impl Random {
    // SplitMix64, with one stream per practice hand.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    pub fn pick(
        &mut self,
        weights: impl Iterator<Item = f64> + Clone,
    ) -> Result<usize, &'static str> {
        let total = weights.clone().sum::<f64>();
        if !total.is_finite() || total <= 0. {
            return Err("No positive weight at this decision.");
        }
        let mut point = (self.next() >> 11) as f64 / (1u64 << 53) as f64 * total;
        let mut last = None;
        for (i, weight) in weights.enumerate() {
            if weight > 0. {
                if point < weight {
                    return Ok(i);
                }
                point -= weight;
                last = Some(i);
            }
        }
        // Rounding at the end of the final positive interval.
        last.ok_or("No positive weight at this decision.")
    }

    pub fn card(&mut self, board: &[Card], holes: &[[Card; 2]; 2]) -> Result<Card, &'static str> {
        let mut deck = (1u64 << 52) - 1;
        for &card in board.iter().chain(holes.iter().flatten()) {
            deck &= !(1 << card);
        }
        // Reject the short interval so every remaining card has equal odds.
        let n = u64::from(deck.count_ones());
        let skip = n.wrapping_neg() % n;
        for _ in 0..16 {
            let x = self.next();
            if x >= skip {
                for _ in 0..x % n {
                    deck &= deck - 1;
                }
                return Ok(deck.trailing_zeros() as Card);
            }
        }
        Err("Could not draw a card within the retry limit.")
    }
}
