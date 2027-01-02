use super::{
    Card, Hand, Plan,
    runouts::{Entry, River, Weights},
};
use crate::table::streets::Tree;

pub(super) struct Pay {
    pub node: usize,
    // Net ticks since the turn, in win, tie, loss order.
    pub amounts: [f64; 3],
}

pub(super) fn outcomes(tree: &Tree) -> Result<[Vec<Pay>; 2], &'static str> {
    let mut rows: [Vec<Pay>; 2] = Default::default();
    for node in 0..tree.node_count() {
        let at = tree.node(node).unwrap();
        if at.actor().is_some() {
            continue;
        }
        let x = at.settle(&[1, 0])?.net;
        let t = at.settle(&[1, 1])?.net;
        let y = at.settle(&[0, 1])?.net;
        for (s, counts) in [[x[0], t[0], y[0]], [y[1], t[1], x[1]]]
            .into_iter()
            .enumerate()
        {
            if counts != [0; 3] {
                rows[s].push(Pay {
                    node,
                    amounts: counts.map(|v| v as f64),
                });
            }
        }
    }
    Ok(rows)
}

const LANES: usize = 8;
// Keep 64 adjacent rows in each worker's scratch space. This block
// is shared by every payoff batch before the next block is read.
const BLOCK: usize = 64;
pub(super) fn index_scratch(terminals: usize, width: usize) -> usize {
    // buffers() already reserves three columns per hand for one batch.
    let n = width.min(1081);
    let extra = 3 * n * terminals.div_ceil(LANES).saturating_sub(1);
    super::RIVERS * (extra + (BLOCK.min(n) * n).div_ceil(LANES)) * size_of::<Batch>()
}
type Batch = [f64; LANES];

#[inline(always)]
fn add(sum: &mut Batch, weights: &[f64], prices: &[Batch]) {
    for (&w, row) in weights.iter().zip(prices) {
        for (v, &p) in sum.iter_mut().zip(row) {
            *v = w.mul_add(p, *v);
        }
    }
}

// Prepare the opponent's win, tie and loss prices once per batch of
// terminal nodes. The same list can serve any consecutive group of hands.
#[inline]
fn fill_prices(group: &[Pay], other: &[Entry], y: &[Hand], reach: &[f64], scratch: &mut [Batch]) {
    let n = other.len();
    for (j, k) in other.iter().enumerate() {
        for (a, p) in group.iter().enumerate() {
            let w = y[k.index].weight * reach[p.node * y.len() + k.index];
            scratch[j][a] = w * p.amounts[0];
            scratch[n + j][a] = w * p.amounts[1];
            scratch[2 * n + j][a] = w * p.amounts[2];
        }
    }
}

#[inline]
fn price_rows(
    group: &[Pay],
    own: &[Entry],
    x: &[Hand],
    matrix: &[f64],
    scratch: &[Batch],
    out: &mut [f64],
) {
    let n = scratch.len() / 3;
    debug_assert_eq!(matrix.len(), own.len() * n);
    let rows = matrix.chunks_exact(n);
    for (h, w) in own.iter().zip(rows) {
        let mut sum = [0.; LANES];
        add(&mut sum, &w[..h.win], &scratch[..h.win]);
        add(&mut sum, &w[h.win..h.tie], &scratch[n + h.win..n + h.tie]);
        add(&mut sum, &w[h.tie..], &scratch[2 * n + h.tie..]);
        let own = &x[h.index];
        let scale = own.weight / own.probability;
        for (p, v) in group.iter().zip(sum) {
            out[p.node * x.len() + h.index] = v * scale;
        }
    }
}

impl Plan {
    /// Net contribution from a specific river, conditional on each
    /// player's starting hand. Sum the 48 outputs to integrate chance.
    /// Supply the opponent's own action reach, with no private card weight.
    /// Input and output use public node first, then [super::Chance::hands].
    /// Nonterminals and blocked hands return zero. Values are in ticks.
    pub fn terminal_prices(
        &self,
        side: usize,
        card: Card,
        reach: &[f64],
    ) -> Result<Vec<f64>, &'static str> {
        let r = self
            .cards
            .rivers
            .iter()
            .find(|r| r.card == card)
            .ok_or("Choose a river outside the turn board.")?;
        let hands = self.cards.chance.hands();
        let n = self.tree.node_count();
        if side > 1
            || reach.len() != hands[1 - side].len() * n
            || reach.iter().any(|v| !(0.0..=1.).contains(v))
        {
            return Err(
                "Supply a live position and one reach probability per opponent hand and node.",
            );
        }
        let mut out = vec![0.; hands[side].len() * n];
        self.prices(r, side, reach, &mut out, &mut Vec::new());
        Ok(out)
    }

    /// Fold branches include all remaining river weights as well. These
    /// sum to one for each hand pair, including when betting ended early.
    pub(super) fn prices(
        &self,
        r: &River,
        side: usize,
        reach: &[f64],
        out: &mut [f64],
        scratch: &mut Vec<Batch>,
    ) {
        let own = &r.order[side];
        let other = &r.order[1 - side];
        let n = other.len();
        if n == 0 || own.is_empty() {
            return;
        }
        let hands = &self.cards.chance.hands;
        let x = &hands[side];
        let y = &hands[1 - side];
        let matrix = match &r.weights {
            Weights::Joint(data) => &data[side],
            Weights::Indexed(pairs, scale) => {
                let groups = self.pay[side].chunks(LANES);
                let base = 3 * n * groups.len();
                let len = base + (BLOCK.min(own.len()) * n).div_ceil(LANES);
                if scratch.capacity() < len {
                    scratch.reserve_exact(len - scratch.len());
                }
                scratch.resize(len, [0.; LANES]);
                let (prices, rows) = scratch.split_at_mut(base);
                for (group, part) in groups.clone().zip(prices.chunks_exact_mut(3 * n)) {
                    fill_prices(group, other, y, reach, part);
                }
                for (i, hands) in own.chunks(BLOCK).enumerate() {
                    let values = &mut rows.as_flattened_mut()[..hands.len() * n];
                    pairs.fill(side, i * BLOCK, *scale, values);
                    for (group, part) in groups.clone().zip(prices.chunks_exact(3 * n)) {
                        price_rows(group, hands, x, values, part, out);
                    }
                }
                return;
            }
            Weights::Disjoint(scale) => {
                scratch.resize(y.len(), [0.; LANES]);
                for group in self.pay[side].chunks(LANES) {
                    for (a, p) in group.iter().enumerate() {
                        let offset = p.node * y.len();
                        for (j, h) in y.iter().enumerate() {
                            scratch[j][a] = h.weight * reach[offset + j];
                        }
                    }
                    super::ranked::sweep(
                        own,
                        other,
                        [x, y],
                        scratch,
                        self.cards.chance.total,
                        |i, [win, tie, loss]| {
                            let factor = *scale * x[i].weight / x[i].probability;
                            for (a, p) in group.iter().enumerate() {
                                let [w, t, l] = p.amounts;
                                out[p.node * x.len() + i] =
                                    (win[a] * w + tie[a] * t + loss[a] * l) * factor;
                            }
                        },
                    );
                }
                return;
            }
        };
        scratch.resize(3 * n, [0.; LANES]);
        for group in self.pay[side].chunks(LANES) {
            fill_prices(group, other, y, reach, scratch);
            price_rows(group, own, x, matrix, scratch, out);
        }
    }
}
