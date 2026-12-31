//! Compute a unilateral response in reverse betting order. Each
//! action's counterfactual difference already includes the other
//! players' reach and assumes average play after that action. Add
//! the gain from the next own choices reached via the action before
//! picking a move. No hidden hand or future card indexes a choice.

mod heads;
mod held;
use super::{COMBOS, Policy, policy::start};
use crate::table::MAX_SEATS;
pub use heads::Duel;
pub use held::{Checkup, Deviation};

impl Policy {
    fn responses(&self, delta: &mut [f64], choices: &mut [u8]) -> [f64; MAX_SEATS] {
        self.gains(delta, u16::MAX, |index, h, values| {
            let mut best = values[h];
            let mut pick = 0;
            for (j, group) in values.as_chunks::<COMBOS>().0.iter().enumerate().skip(1) {
                if group[h] > best {
                    best = group[h];
                    pick = j;
                }
            }
            choices[index] = pick as u8;
            best
        })
    }

    // Selection is complete. Each worker can propagate the chosen
    // values for its assigned seats without writing to shared state.
    fn measure(&self, delta: &mut [f64], choices: &[u8], mask: u16) -> [f64; MAX_SEATS] {
        self.gains(delta, mask, |index, h, values| {
            values[usize::from(choices[index]) * COMBOS + h]
        })
    }

    fn gains(
        &self,
        delta: &mut [f64],
        mask: u16,
        mut value: impl FnMut(usize, usize, &[f64]) -> f64,
    ) -> [f64; MAX_SEATS] {
        let mut gain = [0.; MAX_SEATS];
        let tree = &self.board.tree;
        for i in (0..tree.node_count()).rev() {
            let node = tree.node(i).unwrap();
            let Some(s) = node.actor() else { continue };
            if mask & (1 << s) == 0 {
                continue;
            }
            let mut prev = i;
            while prev != 0 && tree.node(self.parent(prev)).unwrap().actor() != Some(s) {
                prev = self.parent(prev);
            }
            let k = node.choices().len();
            let first = start(node.choices().next().unwrap().1.index());
            for h in 0..COMBOS {
                let best = value(i * COMBOS + h, h, &delta[first..first + k * COMBOS]);
                if prev == 0 {
                    gain[s] += best * self.board.line.weights[s][h];
                } else {
                    delta[start(prev) + h] += best;
                }
            }
        }
        gain
    }
}

struct Item {
    delta: Vec<f64>,
    work: Vec<f64>,
    mass: f64,
    net: f64,
    gain: [f64; MAX_SEATS],
}

impl Item {
    fn new(n: usize, len: usize) -> Result<Self, &'static str> {
        use super::policy::zeros;
        Ok(Self {
            delta: zeros(n)?,
            work: zeros(len)?,
            mass: 0.,
            net: 0.,
            gain: [0.; MAX_SEATS],
        })
    }

    fn evaluate(&mut self, p: &Policy, draw: &super::Draw, both: bool) {
        self.delta.fill(0.);
        self.mass = 0.;
        self.net = 0.;
        let [a, b] = draw.pair;
        let w = &p.board.line.weights;
        let ranks = draw.ranks();
        ranks.sweep(&w[b], false, |h, _, m| self.mass += w[a][h] * m.total);
        self.mass *= draw.weight;
        if self.mass == 0. {
            return;
        }
        p.pass(&ranks, a, b, &mut self.delta, &mut self.work, None);
        self.net = w[a].iter().zip(&self.work).map(|(x, y)| x * y).sum();
        if both {
            p.pass(&ranks, b, a, &mut self.delta, &mut self.work, None);
        }
    }
}
