//! A raise-first-in game with two betting decisions for the original raiser.
//! Amounts are half a big blind. A total includes any blind already posted.
use super::{EXAMPLE, Game, Options, TWO_SIZES};
use crate::table::{Action, Menu};

const STACK: u32 = 200;
const BIG_BLIND: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Totals(u32, Option<u32>);

impl Totals {
    fn new(totals: &[u32], name: &str) -> Result<Self, String> {
        match totals {
            [a] => Ok(Self(*a, None)),
            [a, b] if a < b => Ok(Self(*a, Some(*b))),
            _ => Err(format!(
                "Choose one or two {name} totals in increasing order."
            )),
        }
    }

    fn high(self) -> u32 {
        self.1.unwrap_or(self.0)
    }

    fn amounts(self) -> impl Iterator<Item = u32> {
        std::iter::once(self.0).chain(self.1)
    }
}

/// A six-seat, 100 bb cash exercise with an open and a 3-bet.
/// The remaining players can fold or call before the checkdown.
/// There are no limps, 4-bets, postflop bets or rake.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreeBet {
    open: Totals,
    over: Totals,
}

/// Shortcuts into [ThreeBet::game]. All examples use the first total in each menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    FirstIn,
    /// Big blind facing the button's open. The small blind folds.
    Defend,
    /// Big blind facing a cutoff raise and a button call.
    Squeeze,
    /// Back to the cutoff after the big blind's reraise.
    FaceSqueeze,
    /// The original caller acts again after the cutoff folds.
    Caller,
}

impl Default for ThreeBet {
    fn default() -> Self {
        Self {
            open: Totals(5, None),
            over: Totals(20, None),
        }
    }
}

impl ThreeBet {
    /// One or two totals per menu, in half-blind ticks. Require that every
    /// 3-bet is legal against every open, including a short all-in.
    pub fn new(opens: &[u32], reraises: &[u32]) -> Result<Self, String> {
        let open = Totals::new(opens, "opening")?;
        let over = Totals::new(reraises, "3-bet")?;
        if open.0 < 2 * BIG_BLIND || open.high() >= STACK {
            return Err("Open to 2 through 99.5 bb to leave room for a 3-bet.".into());
        }
        if over.high() > STACK {
            return Err("Each stack has 100 bb. Lower the 3-bet.".into());
        }
        let minimum = (open.high() + (open.high() - BIG_BLIND)).min(STACK);
        if over.0 < minimum {
            return Err(format!(
                "Raise to at least {} bb so the 3-bet works after each open.",
                minimum / BIG_BLIND
            ));
        }
        Ok(Self { open, over })
    }

    pub fn opens(self) -> impl Iterator<Item = u32> {
        self.open.amounts()
    }

    pub fn reraises(self) -> impl Iterator<Item = u32> {
        self.over.amounts()
    }

    pub fn game(self) -> Game {
        Game {
            stacks: vec![STACK; 6],
            button: 3,
            small_blind: 1,
            big_blind: BIG_BLIND,
            ante: 0,
            allow_limps: false,
            raises: [self.open, self.over]
                .map(|sizes| Menu {
                    to: sizes.amounts().collect(),
                    all_in: false,
                })
                .into(),
        }
    }

    /// Default chance budgets for all six rules, including the 4,832-node tree.
    pub fn options(self) -> Options {
        match (self.open.1, self.over.1) {
            (None, None) => EXAMPLE,
            (Some(_), Some(_)) => Options {
                batch_size: 10_240,
                max_memory_mb: 256,
                ..TWO_SIZES
            },
            _ => TWO_SIZES,
        }
    }

    pub fn line(self, situation: Situation) -> Vec<(usize, Action)> {
        use Action::{Call, Fold, RaiseTo};
        use Situation::*;
        let open = RaiseTo(self.open.0);
        let mut line = vec![(0, Fold), (1, Fold), (2, open), (3, Call), (4, Fold)];
        match situation {
            FirstIn => return Vec::new(),
            Defend => return vec![(0, Fold), (1, Fold), (2, Fold), (3, open), (4, Fold)],
            Squeeze => (),
            FaceSqueeze | Caller => line.push((5, RaiseTo(self.over.0))),
        }
        if situation == Caller {
            line.push((2, Fold));
        }
        line
    }

    /// Index of the first raise that a menu edit removed from an existing
    /// [ThreeBet] history. A total must still exist at the same betting depth.
    pub fn removed(self, line: &[(usize, Action)]) -> Option<usize> {
        let mut menus = [self.open, self.over].into_iter();
        line.iter().position(|&(_, a)| match a {
            Action::RaiseTo(t) => menus.next().is_none_or(|m| !m.amounts().any(|x| x == t)),
            _ => false,
        })
    }
}
