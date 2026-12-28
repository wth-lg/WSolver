//! Extra bounds for reports supplied by someone else. Never change the
//! original tree to make a file fit the recipient's budget.
use super::*;
use chop_solver::{
    equity::{COMBOS, combo_index},
    range::Combo,
};
use std::sync::atomic::Ordering;
use wsolver::postflop::Layout;

const INVALID: &str = "The setup and results don’t match. Ask for a fresh export.";
const LARGE: &str =
    "Too much work to review safely. Try a later street, fewer sizes or smaller ranges.";

pub(in crate::desktop) struct Summary {
    pub pot: f32,
    pub stack: f32,
    pub board: Vec<Card>,
    pub stopped: Stop,
    pub iterations: u32,
    pub gap: f64,
    pub mix: Vec<(Action, f64)>,
}

pub(in crate::desktop) fn check_budget(limits: &Limits) -> Result<(), &'static str> {
    if limits.max_memory_mb > Limits::STANDARD_MIB {
        limits.validate().map_err(|_| INVALID)?;
        static LOCAL_ONLY: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
            format!(
                "This solution is local only. To share it, solve again at {} MiB or less.",
                Limits::STANDARD_MIB
            )
        });
        return Err(&LOCAL_ONLY);
    }
    Ok(())
}

pub(in crate::desktop) fn check(
    setup: &Setup,
    report: &[u8],
    cancel: &AtomicBool,
) -> Result<Summary, &'static str> {
    let checkpoint = || {
        if cancel.load(Ordering::Relaxed) {
            Err("Review cancelled.")
        } else {
            Ok(())
        }
    };
    checkpoint()?;
    // In advanced setups the inactive simple menu would otherwise bypass parsing.
    if setup.menus.is_some() && !setup.bets.is_empty() {
        setup.simple_sizes(&mut json!({}), 5).map_err(|_| INVALID)?;
    }
    check_budget(&setup.limits)?;
    let tree = setup.tree().map_err(|_| INVALID)?;
    let index = tree.decision(&setup.line).map_err(|_| INVALID)?.index;
    let spot = tree.spot();
    let native = setup.limits.compact.is_none();
    if native && spot.threads > 8 {
        return Err("Native review supports up to 8 threads. Ask for a solve with fewer threads.");
    }

    // One runout template (4 MiB builder limit), no strategy arrays. f32
    // counts the same public nodes for Native i16. Restore uses the original.
    let mut sizing = spot.clone();
    sizing.storage = chop_solver::cells::Storage::F32;
    let layout = Layout::new(sizing).map_err(|_| LARGE)?;
    let widths = layout.ranges().map(<[_]>::len);
    let rows: usize = tree.decisions().iter().map(|d| widths[d.player]).sum();
    // Include every physical board table, even if suits can be shared.
    let boards = match layout.board().len() {
        3 => 1 + 49 + 49 * 48,
        4 => 1 + 48,
        _ => 1,
    };
    // At most 64 decisions, 5 columns and 1,176 combos per seat.
    if layout.estimate().physical_nodes > 500_000
        || rows > 16_384
        || boards * (widths[0] + widths[1]) > 524_288
    {
        return Err(LARGE);
    }
    checkpoint()?;
    let solved = setup.restore_report(tree, report).map_err(|_| INVALID)?;
    checkpoint()?;
    let s = solved.solution();
    let spot = solved.tree().spot();
    let pot = f64::from(spot.pot);
    let stack = f64::from(spot.stack);
    let slack = (pot + stack) * 0.0001;
    if s.exploitability_pct > 100. * (pot + 2. * stack + slack) / pot || s.seconds > 3600. {
        return Err(INVALID);
    }
    // Native measures at 10, 20, then adaptive intervals of at least
    // ten rounds, unless the iteration or time budget intervenes.
    if native
        && s.iterations < 30
        && !s.iterations.is_multiple_of(10)
        && s.iterations != spot.max_iterations
        && s.seconds < f64::from(setup.limits.max_seconds)
    {
        return Err(INVALID);
    }
    // Native v1's local reader checks finite EVs, but accepts either
    // presence tag. Reconstruct its blocker threshold, even off path.
    for (decision, node) in solved.tree().decisions().iter().zip(&s.nodes) {
        checkpoint()?;
        if native {
            check_support(&solved, node, layout.ranges())?;
        }
        for row in &node.combos {
            for (choice, ev) in decision.choices.iter().zip(&row.ev) {
                if let Some(value) = ev {
                    let v = f64::from(*value);
                    // Terminal values depend on chips committed, including earlier bets.
                    let paid = f64::from(choice.action.amount);
                    let (low, high) = match choice.next {
                        Next::Fold => (-paid, -paid),
                        Next::Showdown => (-paid, pot + paid),
                        _ => (-stack, pot + stack),
                    };
                    let tolerance = 0.0001 * (pot - low);
                    if !(low - tolerance..=high + tolerance).contains(&v) {
                        return Err(INVALID);
                    }
                }
            }
        }
    }
    let decision = Decision::new(&solved, &s.nodes[index]).map_err(|_| INVALID)?;
    Ok(Summary {
        pot: spot.pot,
        stack: spot.stack,
        board: layout.board().to_vec(),
        stopped: s.stopped,
        iterations: s.iterations,
        gap: s.exploitability_pct,
        mix: decision.actions.into_iter().zip(decision.mix).collect(),
    })
}

fn check_support(
    solved: &Solved,
    node: &NodeReport,
    ranges: [&[Combo]; 2],
) -> Result<(), &'static str> {
    let prior = node
        .line
        .split_last()
        .map(|(key, line)| {
            let parent = solved.tree().decision(line)?;
            Ok::<_, String>((
                &solved.solution().nodes[parent.index],
                parent.choice(key)?.column,
            ))
        })
        .transpose()
        .map_err(|_| INVALID)?;
    let mut total = 0.0f32;
    let mut held = [0.0f32; 52];
    let mut same = [0.0f32; COMBOS];
    for (i, hand) in ranges[1 - node.player].iter().enumerate() {
        let reach = prior.map_or(hand.weight, |(parent, column)| {
            let row = &parent.combos[i];
            row.reach * row.strategy[column]
        });
        let [a, b] = hand.cards;
        total += reach;
        held[a as usize] += reach;
        held[b as usize] += reach;
        same[combo_index(a, b)] = reach;
    }
    // chop-solver 0.7.0 report() sums in native combo order in f32.
    let cutoff = 1e-6 * total.max(f32::MIN_POSITIVE);
    for (hand, row) in ranges[node.player].iter().zip(&node.combos) {
        let [a, b] = hand.cards;
        let live = total - held[a as usize] - held[b as usize] + same[combo_index(a, b)];
        if row.ev[0].is_some() != (live > cutoff) {
            return Err(INVALID);
        }
    }
    Ok(())
}
