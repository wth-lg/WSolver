mod index;
use super::{Card, Deck, FourFolds, choose, each, without};
pub use index::{IndexedPairs, RiverIndex};
use std::sync::atomic::{AtomicBool, Ordering};

/// Probability of avoiding the folded cards. Each live player's own
/// range must still be applied once. Folded seats have already been
/// conditioned on the board and all four hands being disjoint.
pub struct Removal {
    deck: Deck,
    available: [Vec<f64>; 6],
}

// For the jth card, replace "all present" by "present except possibly
// this one, minus all present". Earlier cards have already switched
// to absence. Read the lower-order table before updating it.
fn exclude<const K: usize>(rows: &mut [Vec<f64>; 6], j: usize) {
    if j >= K {
        return;
    }
    let (lo, hi) = rows.split_at_mut(K);
    let mut out = hi[0].iter_mut();
    each(|s: [usize; K]| {
        let x = out.next().unwrap();
        *x = lo[K - 1][without(s, j)] - *x;
    });
}

impl FourFolds {
    /// Consume the inclusion table and reuse its storage. Count all
    /// subsets of the live hands and one river, with each card excluded
    /// by inclusion-exclusion. No extra private deal is sampled.
    pub fn removal(self, stop: &AtomicBool) -> Result<Option<Removal>, &'static str> {
        let mut rows = self.covered;
        for j in 0..5 {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            exclude::<5>(&mut rows, j);
            exclude::<4>(&mut rows, j);
            exclude::<3>(&mut rows, j);
            exclude::<2>(&mut rows, j);
            exclude::<1>(&mut rows, j);
        }
        for p in rows.iter_mut().flatten() {
            if !(-1e-9..=1. + 1e-9).contains(p) {
                return Err("Folded-card cancellation was too large.");
            }
            *p = p.clamp(0., 1.);
        }
        // One extra slot for overlapping live hands, which have zero mass.
        rows[5].push(0.);
        Ok(Some(Removal {
            deck: self.deck,
            available: rows,
        }))
    }
}

impl Removal {
    /// Probability that none of the supplied live cards (up to five)
    /// appear in a folded hand. Include the river for its joint weight.
    pub fn free(&self, cards: &[Card]) -> Result<f64, &'static str> {
        let mut ids = self.deck.indices::<5>(cards)?;
        let row = &mut ids[..cards.len()];
        row.sort_unstable();
        let index: usize = row.iter().enumerate().map(|(i, &v)| choose(v, i + 1)).sum();
        Ok(self.available[cards.len()][index])
    }

    /// Card probabilities after specifying two live hands on the turn.
    /// All six hands leave 36 possible rivers. Which 36 depends on what
    /// the folded players held. Index by the original deck's card IDs.
    pub fn rivers(&self, hands: [Card; 4]) -> Result<[f64; 52], &'static str> {
        let weight = self.free(&hands)?;
        if weight <= 1e-10 {
            return Err("These hands have too little support after the folds.");
        }
        let [a, b, c, d] = hands;
        let mut result = [0.; 52];
        for &r in &self.deck.cards {
            if !hands.contains(&r) {
                result[r as usize] = self.free(&[a, b, c, d, r])? / (36. * weight);
            }
        }
        if (result.iter().sum::<f64>() - 1.).abs() > 1e-8 {
            return Err("The remaining river probabilities are too uncertain.");
        }
        Ok(result)
    }
}
