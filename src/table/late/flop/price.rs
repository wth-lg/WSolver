//! Conditional flop prices for one fixed player. The turn and river are
//! hidden until after the last action. Count them once per pair of hands,
//! then use the same nine weights at every possible showdown on that deal.

use super::{Line, Node, Runouts};
use crate::table::{Action, late::evaluate::STACK};
use rayon::prelude::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Net ticks relative to stacks before posting. Four ticks equal 1 bb.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Value {
    pub ticks: f64,
    /// Bounds if decisions without training support from this point on
    /// could vary by private deal. No play can depend on the runout.
    /// Earlier weights, trained rows and the move being priced stay fixed.
    pub low: f64,
    pub high: f64,
    /// Probability of using an unsupported row before this player's net
    /// is decided, starting from the point being valued.
    pub fallback: f64,
}

#[derive(Debug, PartialEq)]
pub struct Move {
    pub action: Action,
    /// Probability under the profile, including any uniform fallbacks.
    pub frequency: f64,
    /// For our decision, force this action against the same two unknown
    /// hands. For an opponent's decision, condition on observing the move.
    /// None if this opponent never takes it.
    pub after: Option<Value>,
}

#[derive(Debug, PartialEq)]
pub struct Price {
    /// Showdown share against all live players ignoring future bets
    /// and folds. Split equally on ties without rounding to whole ticks.
    pub equity: f64,
    /// Net from the current position, including the current decision.
    pub net: Value,
    /// Probability of no counterfactual training support at this node.
    pub actor_fallback: f64,
    /// Empty at a terminal.
    pub moves: Vec<Move>,
}

impl Value {
    fn add(&mut self, w: f64, v: Self) {
        self.ticks += w * v.ticks;
        self.low += w * v.low;
        self.high += w * v.high;
        self.fallback += w * v.fallback;
    }
    fn average(self, w: f64) -> Self {
        Self {
            ticks: self.ticks / w,
            low: self.low / w,
            high: self.high / w,
            fallback: (self.fallback / w).min(1.),
        }
    }
}

#[derive(Default, Clone, Copy)]
struct Sum {
    mass: f64,
    equity: f64,
    net: Value,
    missing: f64,
    frequency: [f64; 2],
    after: [Value; 2],
}

impl Sum {
    fn merge(&mut self, v: Self) {
        self.mass += v.mass;
        self.equity += v.equity;
        self.net.add(1., v.net);
        self.missing += v.missing;
        for i in 0..2 {
            self.frequency[i] += v.frequency[i];
            self.after[i].add(1., v.after[i]);
        }
    }
}

type Returns = [f64; 9];

fn outcomes(line: &Line, n: Node, payout: bool) -> Result<Returns, &'static str> {
    let mut result = [0.; 9];
    for (id, x) in result.iter_mut().enumerate() {
        let mut ranks = [1; 6];
        ranks[line.others[0]] = id / 3;
        ranks[line.others[1]] = id % 3;
        // A live player's payment depends only on which other players
        // beat or tie them, including the order for distributing odd ticks.
        *x = if payout {
            n.settle(&ranks)?.net[line.seat] as f64
        } else {
            let live = line
                .others
                .iter()
                .filter(|&&s| n.live_mask() & (1 << s) != 0);
            if live.clone().any(|&s| ranks[s] > 1) {
                0.
            } else {
                1. / (1 + live.filter(|&&s| ranks[s] == 1).count()) as f64
            }
        };
    }
    Ok(result)
}

fn mean(pay: &Returns, counts: &Returns) -> f64 {
    pay.iter().zip(counts).map(|(p, n)| p * n).sum::<f64>() / f64::from(Runouts::RIVERS)
}

#[derive(Clone, Copy)]
struct Mix {
    p: [f64; 2],
    missing: bool,
}

enum Step {
    End(Returns),
    Play {
        // The two hidden holdings occupy slots 0 and 1, the known one
        // slot 2. Its local lookup always uses the single policy at 0.
        slot: usize,
        policy: Vec<Mix>,
        next: Box<[Step; 2]>,
    },
}

impl Step {
    fn build(line: &Line, n: Node) -> Result<Self, &'static str> {
        let Some(actor) = n.actor().filter(|_| n.live_mask() & (1 << line.seat) != 0) else {
            if n.actor().is_some() {
                return Ok(Self::End([-(n.committed()[line.seat] as f64); 9]));
            }
            return Ok(Self::End(outcomes(line, n, true)?));
        };
        let slot = line.others.iter().position(|&s| s == actor).unwrap_or(2);
        let hands = line
            .fields
            .get(slot)
            .map_or(std::slice::from_ref(&line.own), |v| v.as_slice());
        let policy = hands
            .iter()
            .map(|h| {
                let row = line.profile.lookup(n.index(), h.key).unwrap();
                Mix {
                    p: row.strategy().try_into().unwrap(),
                    missing: row.coverage.counterfactual == 0,
                }
            })
            .collect();
        let mut moves = n.choices();
        let a = moves.next().unwrap().1;
        let b = moves.next().unwrap().1;
        Ok(Self::Play {
            slot,
            policy,
            next: Box::new([Self::build(line, a)?, Self::build(line, b)?]),
        })
    }

    fn visit(&self, hands: [usize; 3], counts: &Returns, root: Option<(&mut Sum, f64)>) -> Value {
        match self {
            Self::End(pay) => {
                let ticks = mean(pay, counts);
                Value {
                    ticks,
                    low: ticks,
                    high: ticks,
                    fallback: 0.,
                }
            }
            Self::Play { slot, policy, next } => {
                let mix = policy[hands[*slot]];
                let a = next[0].visit(hands, counts, None);
                let b = next[1].visit(hands, counts, None);
                let mut v = Value::default();
                v.add(mix.p[0], a);
                v.add(mix.p[1], b);
                if mix.missing {
                    v.fallback = 1.;
                    v.low = a.low.min(b.low);
                    v.high = a.high.max(b.high);
                }
                if let Some((s, w)) = root {
                    if mix.missing {
                        s.missing += w;
                    }
                    for (i, child) in [a, b].into_iter().enumerate() {
                        let mass = w * mix.p[i];
                        s.frequency[i] += mass;
                        s.after[i].add(if *slot == 2 { w } else { mass }, child);
                    }
                }
                v
            }
        }
    }
}

impl Line<'_> {
    /// Enumerate all compatible opponent hands and all common runouts.
    /// Prices are for the player whose cards are known, even if a different
    /// player acts. Exact integration does not make the policy optimal.
    pub fn price(&self, threads: usize, cancel: &AtomicBool) -> Result<Option<Price>, String> {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=16).contains(&threads) {
            return Err("Choose 1–16 workers.".into());
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .stack_size(STACK)
            .build()
            .map_err(|e| e.to_string())?;
        let root = Step::build(self, self.node)?;
        let equity = outcomes(self, self.node, false)?;
        // Fold by first hand in a fixed order, regardless of scheduling.
        let mut groups = vec![Sum::default(); self.cards.pairs().len()];
        let done: Option<()> = pool.install(|| {
            groups.par_iter_mut().enumerate().try_for_each(|(i, s)| {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                for (j, b) in self.fields[1].iter().enumerate() {
                    let w = self.fields[0][i].weight * b.weight;
                    if w == 0. {
                        continue;
                    }
                    let Some(boards) = self.cards.counts(i, j) else {
                        continue;
                    };
                    let counts = std::array::from_fn(|k| f64::from(boards[k / 3][k % 3]));
                    s.mass += w;
                    s.equity += w * mean(&equity, &counts);
                    let net = root.visit([i, j, 0], &counts, Some((s, w)));
                    s.net.add(w, net);
                }
                Some(())
            })
        });
        if done.is_none() || cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut sum = Sum::default();
        for block in groups {
            sum.merge(block);
        }
        let ours = self.node.actor() == Some(self.seat);
        let moves = self
            .node
            .choices()
            .enumerate()
            .map(|(i, (action, _))| {
                let mass = if ours { sum.mass } else { sum.frequency[i] };
                Move {
                    action,
                    frequency: (sum.frequency[i] / sum.mass).min(1.),
                    after: (mass > 0.).then(|| sum.after[i].average(mass)),
                }
            })
            .collect();
        Ok(Some(Price {
            equity: (sum.equity / sum.mass).min(1.),
            net: sum.net.average(sum.mass),
            actor_fallback: sum.missing / sum.mass,
            moves,
        }))
    }
}
