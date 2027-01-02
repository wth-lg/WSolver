//! When neither player folded and no other seats were dealt in, the
//! only coupling left on a river is sharing cards with the opponent.
use super::{Hand, runouts::Entry};

struct Mass<const N: usize> {
    all: [f64; N],
    blocked: [[f64; N]; 52],
}

impl<const N: usize> Mass<N> {
    fn empty() -> Self {
        Self {
            all: [0.; N],
            blocked: [[0.; N]; 52],
        }
    }
    #[inline(always)]
    fn add(&mut self, hand: &Hand, w: [f64; N]) {
        let [a, b] = hand.cards.map(usize::from);
        for (i, x) in w.into_iter().enumerate() {
            self.all[i] += x;
            self.blocked[a][i] += x;
            self.blocked[b][i] += x;
        }
    }
    #[inline(always)]
    fn excluding(&self, hand: &Hand) -> [f64; N] {
        let [a, b] = hand.cards.map(usize::from);
        std::array::from_fn(|i| self.all[i] - self.blocked[a][i] - self.blocked[b][i])
    }
}

/// Opponent weights are indexed in range order, independent of rank.
/// Emit win, tie and loss mass for each hand, before chance scaling.
pub(super) fn sweep<const N: usize>(
    own: &[Entry],
    other: &[Entry],
    hands: [&[Hand]; 2],
    weights: &[[f64; N]],
    total_compatible: f64,
    mut emit: impl FnMut(usize, [[f64; N]; 3]),
) {
    let [x, y] = hands;
    let mut peer = [u16::MAX; 1326];
    let mut total = Mass::empty();
    for k in other {
        let h = &y[k.index];
        peer[h.combo as usize] = k.index as u16;
        total.add(h, weights[k.index]);
    }
    let mut lower = Mass::empty();
    let mut through = Mass::empty();
    let (mut i, mut j) = (0, 0);
    for h in own {
        while i < h.win {
            let k = other[i].index;
            lower.add(&y[k], weights[k]);
            i += 1;
        }
        while j < h.tie {
            let k = other[j].index;
            through.add(&y[k], weights[k]);
            j += 1;
        }
        let hand = &x[h.index];
        // Avoid magnifying cancellation when virtually the entire
        // opposing range contains at least one of our two cards.
        if hand.probability * total_compatible < hand.weight * 1e-5 {
            let mut mass = [[0.; N]; 3];
            for (q, k) in other.iter().enumerate() {
                if hand.together(&y[k.index]).is_some() {
                    let a = usize::from(q >= h.win) + usize::from(q >= h.tie);
                    for (m, &w) in mass[a].iter_mut().zip(&weights[k.index]) {
                        *m += w;
                    }
                }
            }
            emit(h.index, mass);
            continue;
        }
        let won = lower.excluding(hand);
        let tied_or_won = through.excluding(hand);
        let all = total.excluding(hand);
        // The identical pair occurs only in the tie interval. Its
        // two cards were both subtracted, so restore it once there.
        let same = weights
            .get(peer[hand.combo as usize] as usize)
            .copied()
            .unwrap_or([0.; N]);
        let tie = std::array::from_fn(|l| (tied_or_won[l] - won[l] + same[l]).max(0.));
        let lost = std::array::from_fn(|l| (all[l] - tied_or_won[l]).max(0.));
        emit(h.index, [won.map(|m| m.max(0.)), tie, lost]);
    }
}
