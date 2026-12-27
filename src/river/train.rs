use super::{Schedule, Trainer};
use crate::{
    equity::river::Terminal,
    navigation::{Decision, Next},
};

#[derive(Clone, Copy)]
pub(super) enum Pass {
    Train {
        positive: f64,
        negative: f64,
        average: f64,
    },
    Best,
    Average,
}

impl Pass {
    pub(super) fn training(schedule: Schedule, iteration: u32, cap: u32) -> Self {
        let t = f64::from(iteration);
        let u = t / f64::from(cap);
        let (a, b, g) = match schedule {
            Schedule::Stock => (1.5, 0., 3.),
            Schedule::Hs15 => (1. + 3. * u, -1. - 2. * u, 15. - 5. * u),
        };
        let keep = |x: f64| 1. / (1. + t.powf(-x));
        Self::Train {
            positive: keep(a),
            negative: keep(b),
            average: (t / (t + 1.)).powf(g),
        }
    }
}

// Each player's reach includes only that player's prior and earlier actions.
// The action-major arrays belong to the player making this decision.
pub(super) struct State {
    committed: [f32; 2],
    pub reach: [Vec<f32>; 2],
    pub value: [Vec<f64>; 2],
    pub regret: Vec<f64>,
    pub sum: Vec<f64>,
    pub policy: Vec<f64>,
    pub action: Vec<f64>,
    branch: Vec<f32>,
}

impl State {
    pub(super) fn new(sizes: [usize; 2], d: &Decision) -> Self {
        let cells = sizes[d.player] * d.choices.len();
        Self {
            committed: [0.; 2],
            reach: sizes.map(|n| vec![0.; n]),
            value: sizes.map(|n| vec![0.; n]),
            regret: vec![0.; cells],
            sum: vec![0.; cells],
            policy: vec![0.; cells],
            action: vec![0.; cells],
            branch: vec![0.; cells],
        }
    }

    fn choose(&mut self, player: usize, average: bool) {
        let source = if average { &self.sum } else { &self.regret };
        let reach = &self.reach[player];
        let n = reach.len();
        let uniform = n as f64 / source.len() as f64;
        let totals = &mut self.value[player];
        totals.fill(0.);
        for row in source.chunks_exact(n) {
            for (total, &x) in totals.iter_mut().zip(row) {
                *total += x.max(0.);
            }
        }
        for ((row, policy), branch) in source
            .chunks_exact(n)
            .zip(self.policy.chunks_exact_mut(n))
            .zip(self.branch.chunks_exact_mut(n))
        {
            for i in 0..n {
                let p = if totals[i] > 0. {
                    row[i].max(0.) / totals[i]
                } else {
                    uniform
                };
                policy[i] = p;
                branch[i] = (f64::from(reach[i]) * p) as f32;
            }
        }
    }

    fn combine(&mut self, hero: usize, pass: Pass, gain: &mut [f64]) {
        let value = &mut self.value[hero];
        let n = value.len();
        if matches!(pass, Pass::Best) {
            // One action per hero hand after summing over all hidden opponents.
            value.fill(f64::NEG_INFINITY);
            for action in self.action.chunks_exact(n) {
                for (best, &v) in value.iter_mut().zip(action) {
                    *best = best.max(v);
                }
            }
            // Local losses against best continuations telescope to the total
            // gain under own average reach. Summing nonnegative differences
            // preserves small gains that disappear when subtracting root EVs.
            for (q, p) in self.action.chunks_exact(n).zip(self.policy.chunks_exact(n)) {
                for i in 0..n {
                    gain[i] += f64::from(self.reach[hero][i]) * p[i] * (value[i] - q[i]);
                }
            }
            return;
        }
        for (q, p) in self.action.chunks_exact(n).zip(self.policy.chunks_exact(n)) {
            for i in 0..n {
                value[i] += p[i] * q[i];
            }
        }
        if let Pass::Train {
            positive,
            negative,
            average,
        } = pass
        {
            for start in (0..self.action.len()).step_by(n) {
                for (i, &v) in value.iter().enumerate() {
                    let k = start + i;
                    let old = self.regret[k];
                    let discount = if old > 0. { positive } else { negative };
                    self.regret[k] = old * discount + (self.action[k] - v);
                    self.sum[k] =
                        self.sum[k] * average + f64::from(self.reach[hero][i]) * self.policy[k];
                }
            }
        }
    }
}

impl Trainer {
    // A seat's policy and reach depend only on its own regrets and ancestors.
    pub(super) fn forward(&mut self, seat: usize, average: bool) {
        for d in self.tree.decisions() {
            let (prior, rest) = self.states.split_at_mut(d.index + 1);
            let s = &mut prior[d.index];
            let p = d.player;
            if seat == p {
                s.choose(p, average);
            }
            let n = s.reach[p].len();
            for (c, branch) in d.choices.iter().zip(s.branch.chunks_exact(n)) {
                if let Next::Decision(child) = c.next {
                    let next = &mut rest[child - d.index - 1];
                    next.reach[seat].copy_from_slice(if seat == p {
                        branch
                    } else {
                        &s.reach[seat]
                    });
                    next.committed = s.committed;
                    next.committed[p] = c.action.amount;
                }
            }
        }
    }

    pub(super) fn backward(&mut self, hero: usize, pass: Pass) -> Result<(), String> {
        let n = self.plan.combos()[hero].len();
        for d in self.tree.decisions().iter().rev() {
            let (prior, rest) = self.states.split_at_mut(d.index + 1);
            let s = &mut prior[d.index];
            let player = d.player;
            let hands = s.reach[player].len();
            s.value[hero].fill(0.);
            for c in &d.choices {
                let span = c.column * hands..(c.column + 1) * hands;
                let out = if player == hero {
                    &mut s.action[span.clone()]
                } else {
                    &mut self.scratch[..n]
                };
                match c.next {
                    Next::Decision(child) => {
                        out.copy_from_slice(&rest[child - d.index - 1].value[hero])
                    }
                    Next::Fold | Next::Showdown => {
                        if c.next == Next::Fold && player == hero && s.committed[hero] == 0. {
                            out.fill(0.);
                            continue;
                        }
                        let mut terminal = Terminal::new(self.tree.spot().pot, s.committed);
                        terminal.committed[player] = c.action.amount;
                        terminal.folder = (c.next == Next::Fold).then_some(player);
                        let opp = if player == hero {
                            &s.reach[1 - hero][..]
                        } else {
                            &s.branch[span]
                        };
                        self.plan.values(hero, opp, terminal, out)?;
                    }
                    Next::Deal { .. } => return Err("unexpected chance node on river".into()),
                }
                // The opponent's action probabilities already enter through reach.
                if player != hero {
                    for (v, &q) in s.value[hero].iter_mut().zip(out.iter()) {
                        *v += q;
                    }
                }
            }
            if player == hero {
                s.combine(hero, pass, &mut self.gain[hero]);
            }
        }
        Ok(())
    }

    pub(super) fn root_ev(&self, hero: usize) -> f64 {
        let root = &self.states[0];
        root.value[hero]
            .iter()
            .zip(&root.reach[hero])
            .map(|(&v, &w)| v * f64::from(w))
            .sum::<f64>()
            / self.deals
    }
}
