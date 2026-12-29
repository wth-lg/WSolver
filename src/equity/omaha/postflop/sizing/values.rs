use super::super::{Stop, Value};
use super::{Game, Report, Row, Seat};

/// Estimates of a cash game value or a difference between two such
/// values, in net ticks. Floating-point arithmetic can affect both ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub low: f64,
    pub high: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No usable comparison because a tree failed or no bet was legal.
    Incomplete,
    /// At least one nonterminal solve missed its target or had no target.
    Provisional,
    /// The current measurements cannot distinguish a unique leader.
    Overlap,
    /// Index of the only option above all other intervals, check only included.
    Best(usize),
}

impl Interval {
    /// Pass both chip results from the same game, with its locks in force.
    /// Against the opponent's trained strategy we can earn at most our
    /// best response. Our strategy secures at least the starting pot minus
    /// the opponent's best response. The two payoffs always sum to the pot,
    /// including odd-chip ties and returns of unmatched chips.
    pub fn from_responses(game: &Game, seat: Seat, scores: &[Value; 2]) -> Option<Self> {
        let seat = seat as usize;
        let pot = f64::from(game.pot);
        let low = pot - scores[1 - seat].best_response_ev;
        let high = scores[seat].best_response_ev;
        let ev = scores[seat].ev;
        // Guard subtraction and tiny discrepancies in the two traversals.
        // This margin is numerical, independent of the requested solver gap.
        let margin = 1e-10 * (pot + f64::from(*game.stacks.iter().min()?));
        if ![low, high, ev].into_iter().all(f64::is_finite)
            || low > ev + margin
            || high < ev - margin
        {
            return None;
        }
        Some(Interval {
            low: low.min(ev) - margin,
            high: high.max(ev) + margin,
        })
    }
}

impl Report {
    /// Value for the acting seat from the start of the spot.
    pub fn interval(&self, i: usize) -> Option<Interval> {
        let Row { candidate, result } = self.rows.get(i)?;
        Interval::from_responses(&candidate.game, self.seat, &result.as_ref().ok()?.seats)
    }

    /// Change in game value when replacing the original menu with row i.
    /// Both estimates start before OOP acts, even when testing an IP bet.
    pub fn change(&self, i: usize) -> Option<Interval> {
        let tested = self.interval(i)?;
        if i == self.current {
            return Some(Interval { low: 0., high: 0. });
        }
        let original = self.interval(self.current)?;
        Some(Interval {
            low: tested.low - original.high,
            high: tested.high - original.low,
        })
    }

    /// Only rank at-target games with separated response intervals. The
    /// verdict is limited to the tested opening sizes and the given tree.
    pub fn verdict(&self) -> Verdict {
        if self.rows.len() < 2 {
            return Verdict::Incomplete;
        }
        // A separated leader must have the highest upper end as well.
        // Track the next highest upper end while checking every row.
        let mut first = 0;
        let mut leading = Interval {
            low: f64::NEG_INFINITY,
            high: f64::NEG_INFINITY,
        };
        let mut other = f64::NEG_INFINITY;
        let mut missed = false;
        for (i, row) in self.rows.iter().enumerate() {
            let (Ok(m), Some(value)) = (&row.result, self.interval(i)) else {
                return Verdict::Incomplete;
            };
            missed |= !matches!(m.stopped, Stop::Terminal | Stop::Target);
            if value.high > leading.high {
                other = leading.high;
                leading = value;
                first = i;
            } else {
                other = other.max(value.high);
            }
        }
        if missed {
            Verdict::Provisional
        } else if first != 0 && leading.low > other {
            Verdict::Best(first)
        } else {
            Verdict::Overlap
        }
    }
}
