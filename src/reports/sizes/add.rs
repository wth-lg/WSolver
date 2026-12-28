//! Compare one extra river opening at a time. Each finite game is solved from scratch.

use super::*;
use crate::{
    navigation::{Decision, Kind, Next},
    postflop::Preflight,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Percent(f32),
    Bb(f32),
}

impl Size {
    fn append(self, menu: &mut Menu) {
        match self {
            Self::Percent(p) => menu.bet.push(p),
            Self::Bb(b) => menu.bet_chips.push(b),
        }
    }
}

/// Estimated signed change in street-start value for the selected seat, in bb.
/// Includes the numerical margin once, except for an identical game.
#[derive(Debug, Clone, Copy)]
pub struct Gain {
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug)]
pub struct Row {
    /// None for the reference.
    pub request: Option<Size>,
    /// Original ranges, report lines and budgets. Use a measured row for handoff.
    pub spot: Spot,
    /// Compiled check and openings in native order, empty on compilation failure.
    pub choices: Vec<Action>,
    /// New legal action, including any conversion to a shove.
    pub added: Option<Action>,
    /// First row with this game, even if its solve failed.
    pub same_as: Option<usize>,
    pub result: Result<Measurement, Issue>,
    /// Against the original menu. Absent when either measurement is missing.
    pub gain_bb: Option<Gain>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recommendation {
    /// First row for the distinct game that clears the floor and all rivals.
    Add(usize),
    /// At least one addition clears the floor but no winner separates.
    Improved,
    /// Every distinct addition falls below the requested floor.
    Keep,
    /// All requests compiled to the existing game.
    Equivalent,
    /// The floor or a positive improvement remains uncertain.
    Inconclusive,
    /// A row failed, was skipped or missed target.
    Incomplete,
    /// A measured interval contradicts preservation of the original strategy.
    Inconsistent,
}

#[derive(Debug)]
pub struct Report<M = Schedule> {
    pub seat: Seat,
    pub options: Options<M>,
    /// A winner needs a positive lower gain at least this large.
    pub min_gain_bb: f64,
    /// Heuristic f32 allowance of 1e-5 times the largest possible final pot.
    pub margin_bb: f64,
    /// Reference at index zero, then requests in input order.
    pub rows: Vec<Row>,
    pub recommendation: Recommendation,
    pub seconds: f64,
}

impl<M> Report<M> {
    /// Row a minus row b. Two aliases of the same measured game differ by zero.
    pub fn difference(&self, a: usize, b: usize) -> Option<Gain> {
        let x = self.rows.get(a)?;
        let y = self.rows.get(b)?;
        let left = x.result.as_ref().ok()?;
        let right = y.result.as_ref().ok()?;
        if x.same_as.unwrap_or(a) == y.same_as.unwrap_or(b) {
            return Some(Gain {
                lower: 0.,
                upper: 0.,
            });
        }
        Some(Gain {
            lower: left.lower - right.upper - self.margin_bb,
            upper: left.upper - right.lower + self.margin_bb,
        })
    }

    fn assess(&mut self) -> Recommendation {
        use Recommendation::*;
        for i in 0..self.rows.len() {
            self.rows[i].gain_bb = self.difference(i, 0);
        }
        if self
            .rows
            .iter()
            .any(|row| !row.result.as_ref().is_ok_and(|m| m.stopped == Stop::Target))
        {
            return Incomplete;
        }
        let games: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, r)| r.same_as.is_none())
            .map(|(i, r)| (i, r.gain_bb.unwrap()))
            .collect();
        if games.is_empty() {
            return Equivalent;
        }
        if games.iter().any(|(_, gain)| gain.upper < 0.) {
            return Inconsistent;
        }
        if games.iter().all(|(_, gain)| gain.upper < self.min_gain_bb) {
            return Keep;
        }
        let mut result = Inconclusive;
        for &(i, gain) in &games {
            if gain.lower <= 0. || gain.lower < self.min_gain_bb {
                continue;
            }
            if games
                .iter()
                .all(|&(j, _)| i == j || self.difference(i, j).unwrap().lower > 0.)
            {
                return Add(i);
            }
            result = Improved;
        }
        result
    }
}

// Native columns and child indices can move when a percentage precedes a
// fixed bet. Follow the original keys and check both ends of each old edge.
fn extension(reference: &[Decision], tree: &Tree, seat: Seat) -> Result<Option<Action>, String> {
    let opening = match seat {
        Seat::Oop => 0,
        Seat::Ip => tree.decision(&["check"])?.index,
    };
    let mut added = None;
    for old in reference {
        let new = tree.decision(&old.line)?;
        if old.player != new.player {
            return Err("The acting seat changed.".into());
        }
        for c in &old.choices {
            let next = new.choice(&c.key)?;
            if next.action != c.action
                || !(next.next == c.next
                    || matches!((next.next, c.next), (Next::Decision(_), Next::Decision(_))))
            {
                return Err("An existing river action changed.".into());
            }
        }
        for c in &new.choices {
            if old.choices.iter().any(|x| x.key == c.key) {
                continue;
            }
            if added.is_some()
                || new.player != seat as usize
                || new.index != opening
                || !matches!(c.action.kind, Kind::Bet | Kind::AllIn)
            {
                return Err("Only one extra opening bet is allowed.".into());
            }
            added = Some(c.action);
        }
    }
    Ok(added)
}

fn compile(
    reference: &[Decision],
    spot: &mut Spot,
    seat: Seat,
    size: Size,
) -> Result<(Vec<Action>, Option<Action>), String> {
    size.append(opening_menu(spot, Street::River, seat)?);
    let tree = Tree::new(spot.clone())?;
    let added = extension(reference, &tree, seat)?;
    let choices = openings(&tree, seat)?;
    drop(tree);
    if added.is_none() {
        // Distinguish an alias from a request the compiler omits altogether.
        let mut probe = spot.clone();
        let m = clear_openings(&mut probe, Street::River, seat)?;
        m.allin = false;
        size.append(m);
        if openings(&Tree::new(probe)?, seat)?.len() == 1 {
            return Err("No legal opening for this size.".into());
        }
    }
    Ok((choices, added))
}

fn solve(
    spot: &Spot,
    seat: Seat,
    options: Options<impl Copy + Into<Method>>,
    start: Instant,
    cancel: &AtomicBool,
    notify: impl FnMut(Progress),
) -> Result<Measurement, Issue> {
    let left = remaining(start, options.max_seconds, cancel)?;
    let mut check = spot.clone();
    check.max_seconds = Some(left.min(check.max_seconds.unwrap_or(60.)));
    let quote = Preflight::new(check, options.sharing, cancel)
        .map_err(Issue::Failed)?
        .estimate(options.schedule)
        .map_err(|e| Issue::Failed(e.into()))?;
    if !quote.fits_with_reports() {
        return Err(Issue::Failed("Over memory limit with reports.".into()));
    }
    run(spot, seat, options, start, cancel, notify).map(|(m, _)| m)
}

/// Test one or two additional bets separately in an unlocked, unraked f32
/// heads-up river spot. Supply chips in bb. All existing actions stay legal.
/// Values concern the whole game even when comparing IP after a check.
/// A recommendation concerns only these compiled games and uses approximate
/// best-response bounds. A missed target suppresses any recommendation.
///
/// Run on a worker. The shared cooperative deadline (at most 60 seconds)
/// includes setup and callbacks. Each distinct game retains the spot limits.
/// Progress is reported with its row index. Aliases emit no callbacks.
/// Invalid requests fail up front. A legal input that fails to compile or
/// displaces an existing action is reported as a failed row.
pub fn compare<M: Copy + Into<Method>>(
    template: &Spot,
    seat: Seat,
    sizes: &[Size],
    min_gain_bb: f64,
    options: Options<M>,
    cancel: &AtomicBool,
    mut notify: impl FnMut(usize, Progress),
) -> Result<Report<M>, String> {
    let start = Instant::now();
    if validate(template, options.max_seconds, false)? != Street::River || options.max_seconds > 60.
    {
        return Err("Use a river start and at most 60 seconds for the comparison.".into());
    }
    if !(1..=2).contains(&sizes.len())
        || sizes.iter().any(|s| match *s {
            Size::Percent(p) => p < 1. || !(p / 100. * template.pot).is_finite(),
            Size::Bb(b) => b <= 0. || !b.is_finite(),
        })
    {
        return Err("Choose one or two finite sizes of at least 1% pot or positive bb.".into());
    }
    if min_gain_bb < 0. || !min_gain_bb.is_finite() {
        return Err("Choose a finite nonnegative gain floor in bb.".into());
    }
    let tree = Tree::new(template.clone())?;
    let reference = tree.decisions().to_vec();
    let mut plan = vec![(None, template.clone(), Ok((openings(&tree, seat)?, None)))];
    drop(tree);
    for &size in sizes {
        let mut spot = template.clone();
        let compiled = remaining(start, options.max_seconds, cancel)
            .and_then(|_| compile(&reference, &mut spot, seat, size).map_err(Issue::Failed));
        plan.push((Some(size), spot, compiled));
    }
    drop(reference);
    let mut rows: Vec<Row> = Vec::new();
    for (request, spot, compiled) in plan {
        let (choices, added, same_as, result) = match compiled {
            Err(issue) => (Vec::new(), None, None, Err(issue)),
            Ok((choices, added)) => {
                let same_as = rows.iter().position(|r| same_menu(&r.choices, &choices));
                let result = match same_as {
                    Some(i) => rows[i].result.clone(),
                    None => solve(&spot, seat, options, start, cancel, |p| {
                        notify(rows.len(), p)
                    }),
                };
                let result = remaining(start, options.max_seconds, cancel).and(result);
                (choices, added, same_as, result)
            }
        };
        rows.push(Row {
            request,
            spot,
            choices,
            added,
            same_as,
            result,
            gain_bb: None,
        });
    }
    let mut report = Report {
        seat,
        options,
        min_gain_bb,
        margin_bb: tolerance(template),
        rows,
        recommendation: Recommendation::Incomplete,
        seconds: start.elapsed().as_secs_f64(),
    };
    report.recommendation = report.assess();
    Ok(report)
}
