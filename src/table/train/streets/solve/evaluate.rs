use super::{Budget, Hand, Metric, Node, Payoffs, Plan, Seat, hand, mean};
use crate::table::{Action, train::streets::Row};
use std::sync::atomic::{AtomicBool, Ordering};

/// One fixed cash profile on the supplied joint deal distribution.
#[derive(Debug, PartialEq)]
pub struct Evaluation {
    /// Net ticks per deal from before forced posts, in table seat order.
    pub seats: Vec<Seat>,
    /// Mean unilateral improvement in ticks per deal. A multiplayer diagnostic.
    pub mean_gain: f64,
    pub(super) strategy: Vec<f64>,
    pub(super) values: Vec<f64>,
    pub(super) rows: Vec<Metric>,
}

impl Evaluation {
    /// Look up a [Row::index] from this plan, including off-policy decisions.
    pub fn row(&self, index: usize) -> Option<Hand<'_>> {
        hand(index, &self.rows, &self.strategy, &self.values)
    }
}

impl Plan<'_> {
    /// Measure a fixed cash policy and each seat's legal best response without training.
    ///
    /// Calls `policy` once per row in [Row::index] order, including unreachable
    /// lines. Supply every (action, probability) in [Node::choices] order, including
    /// zeros. Each row applies to all worlds with that same visible key. Probabilities
    /// must be in `[0, 1]` and sum to one within 1e-12. Accepted rows are
    /// renormalized before the sweep. Missing, extra or out-of-order actions
    /// reject the whole profile before any seat is evaluated.
    ///
    /// Uses one ungrouped measurement under [Self::solve]'s work and workspace
    /// limits (1–16 workers, 1–256 MiB), excluding caller-owned policy storage.
    /// Cancellation returns Ok(None), including between row callbacks.
    pub fn evaluate<'p, I>(
        &'p self,
        threads: usize,
        max_memory_mb: usize,
        cancel: &AtomicBool,
        mut policy: impl FnMut(Node<'p>, Row<'p>) -> I,
    ) -> Result<Option<Evaluation>, String>
    where
        I: IntoIterator<Item = (Action, f64)>,
    {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        if !(1..=16).contains(&threads) || !(1..=256).contains(&max_memory_mb) {
            return Err("Use 1–16 workers and an evaluation budget of 1–256 MiB.".into());
        }
        let budget = Budget {
            threads,
            max_memory_mb,
            sweeps: 1,
        };
        let Some(schedule) = self.schedule(budget, 0, 0, None, cancel)? else {
            return Ok(None);
        };
        let mut strategy = vec![0.; self.stats.cells];
        for i in 0..self.tree.node_count() {
            let Some(rows) = self.rows(i) else { continue };
            let node = self.tree.node(i).unwrap();
            for row in rows {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                let target = &mut strategy[row.cells.clone()];
                write_row(target, node, row.index, policy(node, row))?;
            }
        }
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let payoffs = Payoffs::cash(self, None);
        schedule.with_jobs(&payoffs, threads, |mut jobs, mut buffers| {
            schedule.traverse(&payoffs, &mut jobs, &strategy, &mut buffers, None, cancel)?;
            schedule.finish(&payoffs, &jobs, strategy, mean(&jobs, payoffs.unit), cancel)
        })
    }
}

pub(in crate::table::train) fn write_row(
    target: &mut [f64],
    node: Node<'_>,
    index: usize,
    input: impl IntoIterator<Item = (Action, f64)>,
) -> Result<(), String> {
    let mut input = input.into_iter();
    let mismatch = || format!("Row {index} needs every legal action in choice order.");
    let mut total = 0.;
    for ((expected, _), slot) in node.choices().zip(target.iter_mut()) {
        let (action, p) = input.next().ok_or_else(mismatch)?;
        if action != expected {
            return Err(mismatch());
        }
        if !(0.0..=1.0).contains(&p) {
            return Err(format!("Row {index} needs finite probabilities in [0, 1]."));
        }
        *slot = p;
        total += p;
    }
    if input.next().is_some() {
        return Err(mismatch());
    }
    if (total - 1.).abs() > 1e-12 {
        return Err(format!("Row {index} probabilities must sum to one."));
    }
    for p in target {
        *p /= total;
    }
    Ok(())
}

#[test]
fn responding_can_reach_a_flop_the_profile_skips() -> Result<(), String> {
    use crate::table::{
        Action::*,
        Game, Menu,
        deals::streets::exact,
        streets::{Postflop, Tree},
    };
    use chop_solver::{cards::parse_card, equity::combo_index};

    let cancel = AtomicBool::new(false);
    let game = Game {
        stacks: vec![8; 2],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let post = Postflop {
        flop: vec![Menu {
            to: vec![2],
            all_in: false,
        }],
        ..Default::default()
    };
    let tree = Tree::new(&game, &post, 32)?;
    let boards = [
        ("2c7d9hJc3s", 2.),
        ("2c7d9hQcKh", 1.),
        ("2c7d9hAsKs", 1.),
        ("Ac4h6s2dJh", 1.),
        ("Ac4h6s9dQh", 1.),
    ];
    let deals = exact(&["AsAd,KcKd", "AsQc,9s9d"], &boards, 1, &cancel)?.unwrap();
    let plan = Plan::new(&tree, &deals, 1, 8, &cancel)?.unwrap();

    let aces = combo_index(parse_card("As")?, parse_card("Ad")?) as u16;
    let nines = combo_index(parse_card("9s")?, parse_card("9d")?) as u16;
    let result = plan
        .evaluate(1, 8, &cancel, |node, row| {
            // The button folds aces, limps kings and always checks or folds on the flop.
            // The big blind bets or folds nines and checks or calls with AQ.
            node.choices().map(move |(a, _)| {
                let play = match (node.board_len(), node.actor(), row.key.combo) {
                    (0, Some(0), c) if c == aces => a == Fold,
                    (0, Some(0), _) => a == Call,
                    (_, Some(0), _) => matches!(a, Check | Fold),
                    (3, _, c) if c == nines => matches!(a, RaiseTo(2) | Fold),
                    _ => matches!(a, Check | Call),
                };
                (a, f64::from(play))
            })
        })?
        .unwrap();

    // Ten compatible worlds, total weight 13. One response per visible flop.
    let check = |v: f64, ticks: f64| assert!((v - ticks / 13.).abs() < 1e-10);
    for (seat, (ev, best, gain)) in result.seats.iter().zip([(-14., 6., 20.), (14., 22., 8.)]) {
        check(seat.ev, ev);
        check(seat.best_response_ev, best);
        check(seat.gain, gain);
    }
    check(result.mean_gain, 14.);
    let facing = tree.replay(&[(0, Call), (1, Check), (1, RaiseTo(2))])?;
    let ace = parse_card("Ac")?;
    let row = plan
        .rows(facing.index())
        .unwrap()
        .find(|r| r.key.combo == aces && r.key.board().contains(&ace))
        .unwrap();
    let hand = result.row(row.index).unwrap();
    assert_eq!(hand.own_reach, 0.);
    check(hand.counterfactual_reach, 1.);
    assert_eq!(hand.action_ev.unwrap(), [-2., 4.]);
    assert_eq!(hand.best_response, Some(1));
    Ok(())
}
