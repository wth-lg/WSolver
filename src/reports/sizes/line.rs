//! Compare subsets at one exact river decision.
use super::*;
use crate::{
    navigation::{
        Choice, Decision,
        restrict::{Removal, Restricted, RestrictedSolution},
    },
    postflop::CompactEstimate,
};

#[derive(Debug, Clone, Copy)]
pub struct PricedChoice<'a> {
    /// Exact key, street total and column in the original tree.
    pub choice: &'a Choice,
    /// Additional payment now, in big blinds.
    pub debit_bb: f64,
}

#[derive(Debug)]
pub struct LineMeasurement {
    /// Both seats' street-start results and the acting seat's value interval.
    pub value: Measurement,
    /// Public line probability over compatible, weighted starting deals.
    pub reach: f64,
    /// Conditional frequencies in kept order, absent for an unreached line.
    pub frequencies: Option<Vec<f64>>,
}

#[derive(Debug)]
pub struct LineRow<'a> {
    pub kept: Vec<PricedChoice<'a>>,
    /// Reapply with `report.source.restrict(&row.removed)`.
    pub removed: Vec<Removal<'a>>,
    /// Includes the charge with reports, even if it exceeded the limit.
    pub quote: Option<CompactEstimate>,
    pub result: Result<LineMeasurement, Issue>,
    /// Estimated loss against row zero, absent if unavailable or inconsistent.
    pub loss_bb: Option<Loss>,
}

#[derive(Debug)]
pub struct LineReport<'a, M = Schedule> {
    pub source: &'a Tree,
    pub decision: &'a Decision,
    pub options: Options<M>,
    pub max_loss_bb: f64,
    pub margin_bb: f64,
    /// Original first. Then subsets in increasing keep-mask order with
    /// the first editable action in native order at bit zero.
    pub rows: Vec<LineRow<'a>>,
    pub suggestion: Suggestion,
    pub seconds: f64,
}

/// Compare every subset of one or two exact [Tree::removal] selections at
/// the same decision. All other choices stay fixed. Omit a shove to pin it.
/// Supply an unlocked f32 river start in bb with `root_values` off. Both
/// seats retrain from the start with no rake. The callback receives the row
/// index and each measurement. Zero seconds lists the planned menus only.
/// Loss concerns the whole game, even when the selected line is never played.
///
/// Run off the UI thread. All games must fit with reports before any trains.
/// The shared clock includes setup, reports and callbacks and is cooperative.
/// Missing measurements or missed targets give [Suggestion::Partial]. Only
/// measured bounds can exclude a smaller menu. The f32 margin is heuristic.
/// The gap measures responses within each menu, including its restrictions.
pub fn simplify_at<'a, M: Copy + Into<Method>>(
    tree: &'a Tree,
    editable: &[Removal<'a>],
    max_loss_bb: f64,
    options: Options<M>,
    cancel: &AtomicBool,
    mut notify: impl FnMut(usize, Progress),
) -> Result<LineReport<'a, M>, String> {
    let start = Instant::now();
    if !max_loss_bb.is_finite() || max_loss_bb < 0. {
        return Err("Choose a finite nonnegative loss tolerance in bb.".into());
    }
    if validate(tree.spot(), options.max_seconds, true)? != Street::River {
        return Err("Choose a river decision.".into());
    }
    if !(1..=2).contains(&editable.len()) {
        return Err("Select one or two legal bets or raises to compare.".into());
    }
    let decision = editable[0].decision();
    if !std::ptr::eq(tree.decision(&decision.line)?, decision)
        || editable
            .iter()
            .any(|r| !std::ptr::eq(r.decision(), decision))
    {
        return Err("Select moves from one decision on this exact tree.".into());
    }
    let mut edits = editable.to_vec();
    edits.sort_unstable_by_key(|r| r.choice().column);
    if edits.len() == 2 && edits[0].choice().column == edits[1].choice().column {
        return Err("Select distinct actions.".into());
    }
    let line = decision.line.iter().map(String::as_str).collect::<Vec<_>>();
    // Fold or check leaves the actor's existing commitment unchanged.
    let paid = f64::from(decision.choices[0].action.amount);
    let method = options.schedule.into();
    let seconds = options.max_seconds;
    let full = (1 << edits.len()) - 1;
    let mut plan = Vec::new();
    for mask in std::iter::once(full).chain(0..full) {
        let cuts = edits
            .iter()
            .enumerate()
            .filter_map(|(i, &r)| (mask & (1 << i) == 0).then_some(r))
            .collect::<Vec<_>>();
        let quote = timed(tree, &cuts, start, seconds, cancel, |game| {
            game.estimate_compact(method, options.sharing, cancel)
        });
        plan.push((cuts, quote));
    }
    let ready = plan
        .iter()
        .all(|(_, q)| q.as_ref().is_ok_and(CompactEstimate::fits_with_reports));
    let mut rows = Vec::new();
    for (i, (removed, quote)) in plan.into_iter().enumerate() {
        let kept = decision
            .choices
            .iter()
            .filter(|c| !removed.iter().any(|r| r.choice().column == c.column))
            .map(|choice| PricedChoice {
                choice,
                debit_bb: f64::from(choice.action.amount) - paid,
            })
            .collect();
        let result = match &quote {
            Err(issue) => Err(issue.clone()),
            Ok(q) if !q.fits_with_reports() => {
                Err(Issue::Failed("Over memory limit with reports.".into()))
            }
            Ok(_) if !ready => Err(Issue::Failed("Another menu failed preflight.".into())),
            Ok(q) => timed(tree, &removed, start, seconds, cancel, |game| {
                let solved =
                    game.solve_compact(method, options.sharing, cancel, |p| notify(i, p))?;
                summarize(&solved, &line, q)
            }),
        };
        rows.push(LineRow {
            kept,
            removed,
            quote: quote.ok(),
            result,
            loss_bb: None,
        });
    }
    let margin_bb = tolerance(tree.spot());
    let suggestion = simplify::assess(
        rows.iter_mut().map(|r| {
            (
                r.kept.len(),
                r.result.as_ref().ok().map(|m| m.value),
                &mut r.loss_bb,
            )
        }),
        max_loss_bb,
        margin_bb,
    );
    Ok(LineReport {
        source: tree,
        decision,
        options,
        max_loss_bb,
        margin_bb,
        rows,
        suggestion,
        seconds: start.elapsed().as_secs_f64(),
    })
}

fn timed<T>(
    tree: &Tree,
    cuts: &[Removal<'_>],
    start: Instant,
    seconds: f64,
    cancel: &AtomicBool,
    run: impl FnOnce(Restricted<'_>) -> Result<T, String>,
) -> Result<T, Issue> {
    remaining(start, seconds, cancel)?;
    let game = tree.restrict(cuts).map_err(Issue::Failed)?;
    let result = game.with_time_limit(remaining(start, seconds, cancel)?, run);
    remaining(start, seconds, cancel)?;
    result.map_err(Issue::Failed)
}

fn summarize(
    solved: &RestrictedSolution<'_>,
    line: &[&str],
    quote: &CompactEstimate,
) -> Result<LineMeasurement, String> {
    let node = solved.decision(line)?;
    let info = solved.info();
    let progress = info.progress;
    let [lower, upper] = bounds(f64::from(solved.source_spot().pot), node.player, progress)?;
    let value = Measurement {
        stopped: solved.stopped(),
        progress,
        physical_nodes: quote.physical_nodes,
        storage: info.storage,
        payload_bytes: info.payload_bytes,
        physical_payload_bytes: info.physical_payload_bytes,
        estimated_bytes: info.estimated_bytes,
        lower,
        upper,
    };
    let dist = solved.distribution(node.index)?;
    Ok(LineMeasurement {
        value,
        reach: dist.as_ref().map_or(0., |d| d.probability),
        frequencies: dist.map(|d| d.actions.iter().map(|a| a.probability).collect()),
    })
}

#[test]
fn reduce_only_the_reply_after_check_bet() -> Result<(), String> {
    let mut spot: Spot = crate::from_json(crate::DEMO.as_bytes())?;
    spot.threads = 1;
    spot.river.bet = vec![50., 100., 300.];
    spot.river.raise_chips = vec![10., 15.];
    spot.raise_cap = 1;
    let mut ip = spot.river.clone();
    ip.bet = vec![50.];
    ip.raise_chips.clear();
    spot.river_ip = Some(ip);
    let tree = Tree::new(spot)?;
    let line = ["check", "bet:5"];
    let edits = [
        tree.removal(&line, 0, "raise:15")?,
        tree.removal(&line, 0, "raise:10")?,
    ];
    let report = simplify_at(
        &tree,
        &edits,
        0.1,
        Options::default(),
        &false.into(),
        |_, _| {},
    )?;
    assert_eq!(report.suggestion, Suggestion::Smaller(1));
    let row = &report.rows[1];
    let view = report.source.restrict(&row.removed)?;
    assert_eq!(view.decision(&line)?.choices.len(), 2);
    assert_eq!(view.decisions()[0].choices.len(), 4);
    assert!(row.loss_bb.unwrap().upper <= 0.1);
    Ok(())
}
