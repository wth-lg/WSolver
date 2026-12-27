use super::{Average, Budget, Root, Row, Status};
use crate::{Spot, Stop, equity::Equity};
use chop_solver::cards::card_name;
use std::collections::BTreeMap;

pub(super) fn solve(
    mut spot: Spot,
    equity: &Equity,
    threads: usize,
    budget: Budget<'_>,
) -> Result<Status, String> {
    spot.root_values = true;
    spot.threads = threads;
    spot.max_iterations = budget.max_iterations;
    spot.max_memory_mb = budget.max_memory_mb;
    spot.max_seconds = Some(budget.max_seconds);
    spot.target_exploitability = budget.target_pct;
    let result = crate::solve(spot)?;
    let gap_pct = result.exploitability_pct;
    let iterations = result.iterations;
    if result.stopped != Stop::Target || gap_pct > f64::from(budget.target_pct) {
        return Ok(Status::Unfinished {
            stopped: result.stopped,
            iterations,
            gap_pct,
        });
    }

    // Equity reach is the marginal of all legal weighted pairs. The solver's
    // own reach alone would give excess weight to hands blocking the opponent.
    let reach = equity.players.each_ref().map(|p| {
        p.combos
            .iter()
            .map(|r| (r.hand.cards.map(card_name).concat(), r.reach))
            .collect::<BTreeMap<_, _>>()
    });
    let values = result.root_values.ok_or("missing root values")?;
    let mut ev = [0.; 2];
    for (i, side) in values.iter().enumerate() {
        for hand in side {
            let w = reach[i].get(&hand.cards).ok_or("missing root hand")?;
            let value = hand
                .ev
                .filter(|x| x.is_finite())
                .ok_or("unavailable root EV")?;
            ev[i] += w * f64::from(value);
        }
    }
    let node = &result.nodes[0];
    let mut actions: Vec<_> = node.actions.iter().map(|&a| (a, 0.)).collect();
    for combo in &node.combos {
        let w = reach[0]
            .get(&combo.cards)
            .ok_or("missing root strategy hand")?;
        for ((_, freq), &p) in actions.iter_mut().zip(&combo.strategy) {
            if !(0.0..=1.).contains(&p) {
                return Err("invalid action frequency".into());
            }
            *freq += w * f64::from(p);
        }
    }
    Ok(Status::Target {
        iterations,
        gap_pct,
        root: Root { ev, actions },
    })
}

type Means = (Option<Average<[f64; 2]>>, Option<Average<Root>>);

pub(super) fn averages(rows: &[Row]) -> Result<Means, String> {
    let mut showdown = Average {
        coverage: 0.,
        mean: [0.; 2],
    };
    let mut strategy = Average {
        coverage: 0.,
        mean: Root {
            ev: [0.; 2],
            actions: vec![],
        },
    };
    for row in rows {
        let w = row.probability;
        if let Some(s) = &row.showdown {
            showdown.coverage += w;
            for (sum, x) in showdown.mean.iter_mut().zip(s.equity) {
                *sum += w * x;
            }
        }
        if let Status::Target { root, .. } = &row.status {
            if strategy.coverage == 0. {
                strategy.mean.actions = root.actions.iter().map(|&(a, _)| (a, 0.)).collect();
            }
            let actions = &mut strategy.mean.actions;
            if !actions
                .iter()
                .map(|a| a.0)
                .eq(root.actions.iter().map(|a| a.0))
            {
                return Err("child root actions differ across cards".into());
            }
            strategy.coverage += w;
            for (sum, x) in strategy.mean.ev.iter_mut().zip(root.ev) {
                *sum += w * x;
            }
            for ((_, sum), (_, p)) in actions.iter_mut().zip(&root.actions) {
                *sum += w * p;
            }
        }
    }
    let equity = (showdown.coverage > 0.).then(|| {
        showdown.mean = showdown.mean.map(|x| x / showdown.coverage);
        showdown
    });
    let strategy = (strategy.coverage > 0.).then(|| {
        strategy.mean.ev = strategy.mean.ev.map(|x| x / strategy.coverage);
        for (_, p) in &mut strategy.mean.actions {
            *p /= strategy.coverage;
        }
        strategy
    });
    Ok((equity, strategy))
}
