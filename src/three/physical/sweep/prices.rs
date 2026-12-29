use super::{Profile, Sweep, check};
use crate::three::physical::Storage;
use crate::three::physical::{Card, Decision, Hand};
use std::sync::atomic::AtomicBool;

#[derive(Debug)]
pub struct Analysis {
    pub decision: Decision,
    /// Same order as [Decision::hands]. Missing when the two opponents
    /// have no joint reach against this hand, even if we deviate.
    pub prices: Vec<Option<Prices>>,
}

/// Conditional net ticks relative to stacks at the start of the study.
/// Both lists follow the order of the current node's legal actions.
#[derive(Debug)]
pub struct Prices {
    /// Choose each action once, then follow the profile.
    pub after: Vec<f64>,
    /// Choose each action once, then act optimally against both fixed
    /// opponents using only future public cards and this player's hand.
    pub best: Vec<f64>,
    /// Expected value of following the profile from this decision.
    pub policy: f64,
}

impl<T: Storage> Profile<T> {
    /// Upper bound for the game, profile, one traversal, decision row
    /// storage and the returned prices. Excludes allocator overhead.
    pub fn analysis_bytes(&self) -> usize {
        let hands = self.game.cards().hands.each_ref().map(Vec::len);
        let n = hands.into_iter().max().unwrap();
        let extra = size_of::<Analysis>()
            + 7 * size_of::<f64>()
            + n * (size_of::<Hand>()
                + size_of::<Option<Prices>>()
                + size_of::<bool>()
                + (1 + 3 * 7) * size_of::<f64>());
        self.evaluation_bytes() + extra
    }

    /// Compare every legal action against the same two opposing ranges.
    /// A player need not have followed the profile to get here. Opponent
    /// reach includes folded players, who still remove private cards.
    pub fn analyze(
        &self,
        node: usize,
        board: &[Card],
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Analysis, String> {
        check(cancel)?;
        let load = self.game.table.work(self.game.stats());
        load.check()?;
        if !(1..=4096).contains(&memory_mib) || self.analysis_bytes() > memory_mib << 20 {
            return Err(format!(
                "action analysis needs {} MiB. Use 1–4096 MiB or a smaller tree.",
                self.analysis_bytes().div_ceil(1 << 20)
            ));
        }
        let decision = self.inspect(node, board, cancel)?;
        let game = &self.game;
        let cols = game.columns(node, board).unwrap();
        let public = game.cards().lookup(board).unwrap();
        let mut prices = decision
            .hands
            .iter()
            .map(|h| {
                (h.opposing_mass > 0.).then(|| Prices {
                    after: Vec::with_capacity(cols.actions),
                    best: Vec::with_capacity(cols.actions),
                    policy: 0.,
                })
            })
            .collect::<Vec<_>>();
        if prices.iter().any(Option::is_some) {
            let sweep = Sweep::new(game, cancel);
            let reach = self.reaches(node, board);
            let mut result = vec![0.; 2 * sweep.total];
            let mut scratch = vec![0.; sweep.footprint().space(node)];
            let mut scans = load.buffers(1);
            let first = game.map.blocks[node].first;
            for a in 0..cols.actions {
                check(cancel)?;
                let child = first + a;
                let b = game.map.blocks[child];
                let start = cols.start + b.offset;
                let rows = &self.policy[start..start + b.copies * b.span];
                // Own action probability is absent from own counterfactual
                // values. Evaluate every branch even for a zero-weight move.
                sweep.visit(
                    child,
                    public,
                    reach.each_ref().map(Vec::as_slice),
                    rows,
                    &mut result,
                    super::Scratch {
                        values: &mut scratch,
                        scans: &mut scans,
                    },
                )?;
                for (h, p) in decision.hands.iter().zip(&mut prices) {
                    let Some(p) = p else { continue };
                    let i = sweep.base[cols.seat] + h.index;
                    let value = result[i] / h.opposing_mass;
                    p.after.push(value);
                    p.best.push(result[sweep.total + i] / h.opposing_mass);
                    p.policy += value * h.policy[a];
                }
            }
        }
        check(cancel)?;
        Ok(Analysis { decision, prices })
    }
}
