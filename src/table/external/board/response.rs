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
    fn responses(&self, delta: &mut [f64], choices: &mut [u8], select: bool) -> [f64; MAX_SEATS] {
        let mut gain = [0.; MAX_SEATS];
        let tree = &self.board.tree;
        for i in (0..tree.node_count()).rev() {
            let node = tree.node(i).unwrap();
            let Some(s) = node.actor() else { continue };
            let mut prev = i;
            while prev != 0 && tree.node(self.parent(prev)).unwrap().actor() != Some(s) {
                prev = self.parent(prev);
            }
            let k = node.choices().len();
            let first = start(node.choices().next().unwrap().1.index());
            let pick = &mut choices[i * COMBOS..(i + 1) * COMBOS];
            // Children occupy consecutive columns, in action order.
            for (h, index) in pick.iter_mut().enumerate() {
                let mut j = usize::from(*index);
                let mut best = delta[first + j * COMBOS + h];
                if select {
                    for a in 0..k {
                        let x = delta[first + a * COMBOS + h];
                        if x > best {
                            best = x;
                            j = a;
                        }
                    }
                    *index = j as u8;
                }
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
}

impl Item {
    fn new(n: usize, len: usize) -> Result<Self, &'static str> {
        use super::policy::zeros;
        Ok(Self {
            delta: zeros(n)?,
            work: zeros(len)?,
            mass: 0.,
            net: 0.,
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
