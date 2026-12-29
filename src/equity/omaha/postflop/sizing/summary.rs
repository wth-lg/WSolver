use super::{Interval, Report, Verdict};

/// One group of opening menus in a complete [super::Openings::subsets] report.
/// Values are measured from the start of the game, in chips for the seat
/// whose choices vary. A check is always allowed and is not counted as a bet.
#[derive(Clone, Debug)]
pub struct SizeChoice {
    pub bets: usize,
    /// Index with the highest lower bound in this group. This is only
    /// a clear leader over its peers when there is a single contender.
    pub example: usize,
    /// Indices whose value intervals still allow a win or a tie in this group.
    pub contenders: Vec<usize>,
    /// Best value attainable with this many sizes. When intervals overlap
    /// the example may earn less than the high end.
    pub value: Interval,
    /// Improvement over the best menu with one fewer price. Zero for check only.
    pub gain: Interval,
    /// How much the specific example could cost versus having every price.
    pub cost: Interval,
}

fn contains(menu: &[u32], subset: &[u32]) -> bool {
    subset.iter().all(|price| menu.contains(price))
}

fn difference(larger: Interval, smaller: Interval) -> Interval {
    Interval {
        low: (larger.low - smaller.high).max(0.),
        high: larger.high - smaller.low,
    }
}

impl Report {
    /// Bound the value of each additional price. Require a complete set of
    /// subsets with at least one bet. A missing or off-target game, invalid
    /// interval or inconsistent bounds suppresses this summary.
    pub fn by_size(&self) -> Option<Vec<SizeChoice>> {
        if !matches!(self.rows.len(), 2 | 4 | 8 | 16)
            || matches!(self.verdict(), Verdict::Incomplete | Verdict::Provisional)
        {
            return None;
        }
        let prices = |i: usize| self.rows[i].candidate.amounts.as_slice();
        let n = self.rows.len();
        let full = (0..n).max_by_key(|&i| prices(i).len())?;
        let count = prices(full).len();
        if count != n.ilog2() as usize {
            return None;
        }

        // All 2^count rows must be distinct subsets of the same price set.
        // A player can always ignore an added price. Each subset therefore
        // supplies a lower bound, and each superset supplies an upper bound.
        let mut bounds = (0..n)
            .map(|i| self.interval(i))
            .collect::<Option<Vec<_>>>()?;
        for i in 0..n {
            let menu = prices(i);
            if !contains(prices(full), menu)
                || menu.windows(2).any(|p| p[0] >= p[1])
                || (0..i).any(|j| prices(j) == menu)
            {
                return None;
            }
            let mut v = bounds[i];
            for (j, bound) in bounds.iter().enumerate() {
                if contains(menu, prices(j)) {
                    v.low = v.low.max(bound.low);
                } else if contains(prices(j), menu) {
                    v.high = v.high.min(bound.high);
                }
            }
            if v.low > v.high {
                return None;
            }
            bounds[i] = v;
        }

        let zero = Interval { low: 0., high: 0. };
        let mut choices = Vec::with_capacity(count + 1);
        let mut previous = None;
        for bets in 0..=count {
            let group = (0..n).filter(|&i| prices(i).len() == bets);
            let example = group
                .clone()
                .max_by(|&i, &j| bounds[i].low.total_cmp(&bounds[j].low))?;
            let low = bounds[example].low;
            let high = group.clone().map(|i| bounds[i].high).reduce(f64::max)?;
            let value = Interval { low, high };
            let contenders = group.filter(|&i| bounds[i].high >= low).collect();
            choices.push(SizeChoice {
                bets,
                example,
                contenders,
                value,
                gain: previous.map_or(zero, |v| difference(value, v)),
                cost: if example == full {
                    zero
                } else {
                    difference(bounds[full], bounds[example])
                },
            });
            previous = Some(value);
        }
        Some(choices)
    }
}
