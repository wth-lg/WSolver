//! Price strict subsets of one seat's legal opening actions.

use super::*;
use crate::navigation::Kind;

/// Estimated street-start value lost by restricting the selected seat, in bb.
/// For value intervals [L, U], the endpoints are `L_wide - U_reduced - margin`
/// and `U_wide - L_reduced + margin`. Removing only our actions cannot improve
/// our equilibrium value, so the lower endpoint is at least zero.
#[derive(Debug, Clone, Copy)]
pub struct Loss {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug)]
pub struct Reduction {
    /// Original budgets. Measured rows retain all still-legal report lines.
    pub spot: Spot,
    /// Check and distinct openings in bb. Planned actions for skipped rows.
    pub choices: Vec<Action>,
    /// Street-start OOP frequencies, including when simplifying IP.
    pub root_mix: RootMix,
    pub result: Result<Measurement, Issue>,
    /// Zero for the measured reference. Absent if either measurement is
    /// missing or the intervals contradict subset monotonicity beyond the margin.
    pub loss_bb: Option<Loss>,
    /// Wall time including preparation and callbacks for this row.
    pub seconds: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suggestion {
    /// Row index of a minimum-size menu within tolerance. Among qualifying
    /// menus of that size, prefer the smallest upper loss, then the first row.
    Smaller(usize),
    /// Every strict subset exceeds tolerance, or no opening can be removed.
    KeepOriginal,
    /// A smaller menu could still qualify, or the measurements disagree.
    Inconclusive,
    /// A run was skipped, failed or did not reach its target.
    Partial,
}

#[derive(Debug)]
pub struct Simplification<M = Schedule> {
    pub seat: Seat,
    pub options: Options<M>,
    pub max_loss_bb: f64,
    /// Same f32 heuristic as [Report::tolerance], applied once per difference.
    pub margin_bb: f64,
    /// Original spot first, then every proper subset in increasing bit-mask
    /// order. Bit zero is the first editable action in native order.
    pub rows: Vec<Reduction>,
    /// Total elapsed time including validation and construction of the reference tree.
    pub seconds: f64,
    pub suggestion: Suggestion,
}

fn assess(rows: &mut [Reduction], limit: f64, margin: f64) -> Suggestion {
    let Ok(wide) = rows[0].result else {
        return Suggestion::Partial;
    };
    rows[0].loss_bb = Some(Loss {
        lower: 0.,
        upper: 0.,
    });
    let mut partial = wide.stopped != Stop::Target;
    // Rank by number of actions, worst estimated loss, then stable row index.
    let mut best = (rows[0].choices.len(), 0., 0);
    for (i, row) in rows.iter_mut().enumerate().skip(1) {
        let Ok(m) = row.result else {
            partial = true;
            continue;
        };
        partial |= m.stopped != Stop::Target;
        let upper = wide.upper - m.lower + margin;
        if upper < 0. {
            continue;
        }
        row.loss_bb = Some(Loss {
            lower: (wide.lower - m.upper - margin).max(0.),
            upper,
        });
        let rank = (row.choices.len(), upper, i);
        if upper <= limit && rank < best {
            best = rank;
        }
    }
    let (size, _, index) = best;
    if partial {
        Suggestion::Partial
    } else if rows.iter().any(|r| {
        r.loss_bb
            .is_none_or(|loss| r.choices.len() < size && loss.lower <= limit)
    }) {
        Suggestion::Inconclusive
    } else if index == 0 {
        Suggestion::KeepOriginal
    } else {
        Suggestion::Smaller(index)
    }
}

/// Find the fewest opening sizes this seat can keep within `max_loss_bb`.
/// Supply a no-rake street start in big blinds (one chip = one bb), with f32
/// storage, no locks and root_values off. Check and a separately enabled
/// all-in stay fixed. A threshold shove without that flag is editable.
///
/// Counts up to four editable actions after native merging. Both players
/// adapt from the street start even for IP after check. This estimates game
/// value loss. Exploitability of a reduced policy in the wider game is unknown.
/// Subtract opposite best-response interval endpoints and widen by a
/// heuristic f32 margin. Only target results in every game can yield a
/// suggestion. An unresolved smaller menu prevents claiming minimum size.
///
/// Run on a worker. The callback receives the row index and each measurement.
/// The cooperative report clock covers setup, callbacks and all solves as in
/// [compare]. Zero seconds lists the planned menus without training.
///
/// ```
/// use std::sync::atomic::AtomicBool;
/// use wsolver::reports::sizes::{simplify, Options, Seat, Suggestion};
/// let mut spot: wsolver::Spot = wsolver::from_json(wsolver::DEMO.as_bytes())?;
/// let mut ip = spot.river.clone();
/// ip.bet.clear(); // A check leads to showdown.
/// spot.river_ip = Some(ip);
/// spot.river.bet = vec![50., 100., 150., 300.];
/// let report = simplify(&spot, Seat::Oop, 0.1, Options::default(),
///                       &AtomicBool::new(false), |_, _| {})?;
/// # assert!(matches!(report.suggestion, Suggestion::Smaller(_)));
/// if let Suggestion::Smaller(i) = report.suggestion {
///     let row = &report.rows[i];
///     println!("{:?} costs at most an estimated {} bb", row.choices, row.loss_bb.unwrap().upper);
///     let next_spot = row.spot.clone();
/// }
/// # Ok::<(), String>(())
/// ```
pub fn simplify<M: Copy + Into<Method>>(
    template: &Spot,
    seat: Seat,
    max_loss_bb: f64,
    options: Options<M>,
    cancel: &AtomicBool,
    mut notify: impl FnMut(usize, Progress),
) -> Result<Simplification<M>, String> {
    let start = Instant::now();
    if !max_loss_bb.is_finite() || max_loss_bb < 0. {
        return Err("Choose a finite nonnegative loss tolerance in bb.".into());
    }
    let street = validate(template, options.max_seconds, true)?;
    let reference = openings(&Tree::new(template.clone())?, seat)?;
    let allin = clear_openings(&mut template.clone(), street, seat)?.allin;
    let fixed = |a: &Action| a.kind == Kind::Check || (a.kind == Kind::AllIn && allin);
    let count = reference.iter().filter(|a| !fixed(a)).count();
    if count > 4 {
        return Err(
            "Choose at most four distinct legal opening sizes besides an explicit all-in.".into(),
        );
    }
    let full = (1 << count) - 1;
    let mut rows = Vec::with_capacity(full + 1);
    for mask in std::iter::once(full).chain(0..full) {
        let started = Instant::now();
        let mut spot = template.clone();
        let mut choices = reference.clone();
        if mask != full {
            let menu = clear_openings(&mut spot, street, seat)?;
            let mut bit = 1;
            choices.retain(|a| {
                if fixed(a) {
                    return true;
                }
                let keep = mask & bit != 0;
                bit <<= 1;
                if keep {
                    menu.bet_chips.push(a.amount);
                }
                keep
            });
        }
        let result = (|| {
            remaining(start, options.max_seconds, cancel)?;
            if mask != full {
                let actual = revised(&mut spot, template, seat).map_err(Issue::Failed)?;
                if !same_menu(&actual, &choices) {
                    return Err(Issue::Failed(
                        "Cannot reproduce the selected legal amounts.".into(),
                    ));
                }
                choices = actual;
            }
            run(&spot, seat, options, start, cancel, |p| {
                notify(rows.len(), p)
            })
        })();
        let (result, root_mix) = match result {
            Ok((m, mix)) => (Ok(m), mix),
            Err(issue) => (Err(issue), vec![]),
        };
        rows.push(Reduction {
            spot,
            choices,
            root_mix,
            result,
            loss_bb: None,
            seconds: started.elapsed().as_secs_f64(),
        });
    }
    let margin_bb = tolerance(template);
    let suggestion = assess(&mut rows, max_loss_bb, margin_bb);
    Ok(Simplification {
        seat,
        options,
        max_loss_bb,
        margin_bb,
        rows,
        suggestion,
        seconds: start.elapsed().as_secs_f64(),
    })
}
