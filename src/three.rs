//! Three-seat Hold'em. [physical] indexes public cards from the flop, turn
//! or river. [Game] supports fixed and trained turn policies through physical
//! rivers using the public betting tree, without locks, rake or raises.
//! Seats are zero-based. Amounts use the input chip unit.
//! Ranges and actions use native f32 precision. Policy rows and sums use f64.
//!
//! ```
//! use std::sync::atomic::AtomicBool;
//! use wsolver::three::{Game, Step, Action, Kind::*, parse_card};
//! let spot = wsolver::from_json(br#"{
//!   "board":"As 7d 5c 2h", "ranges":["JsJh,QhQd","AhAd","KcKd"],
//!   "pot":12, "stacks":[16,3,16], "raise_cap":0,
//!   "turn":{"bet":[50],"allin":false}, "river":{"bet":[50],"allin":false},
//!   "target_exploitability":0, "max_iterations":1
//! }"#)?;
//! let stop = AtomicBool::new(false);
//! let game = Game::new(&spot, &stop)?;
//! let profile = game.profile(&stop, |_, row| row.fill(1. / row.len() as f64))?;
//! let act = |seat, kind, amount| Step::Act { seat, action: Action { kind, amount } };
//! let line = [act(0, Bet, 6.), act(1, Call, 3.), act(2, Call, 6.),
//!             Step::River(parse_card("Qs")?), act(0, AllIn, 10.)];
//! let river = profile.inspect(&line, &stop)?;
//! assert_eq!(river.cost(1), Some(10.));
//! let kings = river.hand([parse_card("Kc")?, parse_card("Kd")?]).unwrap();
//! assert_eq!(kings.policy, [0.5, 0.5]);
//! // Change just this move. All subsequent play stays fixed.
//! let prices = profile.price(&line, kings.cards, &stop)?.unwrap();
//! assert_eq!(prices.actions[0].net, -6.); // fold
//! assert_eq!(prices.actions[1].net, -3.); // call
//! assert_eq!(prices.policy, -4.5);
//! assert_eq!(prices.best - prices.actions[0].net, 3.);
//! // A full response can also change earlier and later moves.
//! let seats = profile.evaluate(&stop)?;
//! assert!((seats.iter().map(|v| v.policy).sum::<f64>() - 12.).abs() < 1e-10);
//! // A new game can also learn a profile for the same queries.
//! use wsolver::postflop::update::Schedule;
//! let game = Game::new(&spot, &stop)?;
//! let quote = game.training_quote(128)?;
//! let trained = game.train(128, Schedule::Stock, &stop, |_| {})?;
//! let river = trained.profile.price(&line, kings.cards, &stop)?;
//! assert!(river.is_some());
//! # Ok::<(), String>(())
//! ```

mod inspect;
pub mod physical;
mod value;

use crate::ThreeSpot;
use chop_solver::{
    cards::parse_board,
    range::{Combo, parse_range},
    three::{Node, build},
};
use std::sync::atomic::{AtomicBool, Ordering};

pub use chop_solver::{
    cards::{Card, parse_card},
    three::Layer,
    tree::{Action, Kind},
};
pub use inspect::{Hand, Next, State};
pub use value::{Price, Prices, TrainQuote, Trained, ValueQuote, Values};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Exact menu action. Its amount is a street total, including for calls.
    Act {
        seat: usize,
        action: Action,
    },
    River(Card),
}

/// The public history and acting player's two cards are the strategy key.
pub struct Info<'a> {
    pub line: &'a [Step],
    pub seat: usize,
    pub hand: [Card; 2],
    pub actions: &'a [Action],
}

#[derive(Debug, Clone, Copy)]
pub struct Quote {
    pub combos: [usize; 3],
    /// Upper bound on triples visited in one read, before card removal.
    pub candidates: usize,
    /// Includes unused rows for hands blocked by a river.
    pub policy_bytes: usize,
    /// One read's vector payloads and result, excluding allocator overhead.
    pub workspace_bytes: usize,
    /// Retained geometry and ranges, excluding allocator overhead.
    pub game_bytes: usize,
}

pub struct Game {
    board: [Card; 4],
    pot: f32,
    stacks: [f32; 3],
    hands: [Vec<Combo>; 3],
    tree: Branch,
    cap: usize,
    prior: f64,
    quote: Quote,
}

pub struct Profile {
    game: Game,
    policy: Vec<f64>,
}

// Index the dependency's shape once. A river subtree shares its geometry
// across all 48 cards, but each decision owns separate rows for each card.
enum Branch {
    Decision(Decision),
    River(Box<Branch>),
    End { pots: Vec<Layer>, put: [f32; 3] },
}

struct Decision {
    seat: usize,
    actions: Vec<Action>,
    children: Vec<Branch>,
    // Two cell offsets fit in the original 64-bit slot. Admitted
    // policies are capped at 128 MiB, well below u32::MAX cells.
    base: u32,
    column: u32,
}

fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("three-seat profile cancelled".into())
    } else {
        Ok(())
    }
}

impl Branch {
    fn index(node: Node, boards: usize, quote: &mut Quote) -> Result<Self, String> {
        Ok(match node {
            Node::Decision {
                player,
                actions,
                children,
            } => {
                let base = u32::try_from(quote.policy_bytes / size_of::<f64>())
                    .map_err(|_| "three-seat policy index overflow")?;
                quote.policy_bytes +=
                    boards * quote.combos[player] * actions.len() * size_of::<f64>();
                let mut indexed = Vec::with_capacity(children.len());
                for child in children {
                    indexed.push(Self::index(child, boards, quote)?);
                }
                quote.game_bytes += actions.capacity() * size_of::<Action>()
                    + indexed.capacity() * size_of::<Branch>();
                Self::Decision(Decision {
                    seat: player,
                    actions,
                    children: indexed,
                    base,
                    column: 0,
                })
            }
            Node::River(next) => {
                quote.game_bytes += size_of::<Branch>();
                Self::River(Box::new(Self::index(*next, 48, quote)?))
            }
            Node::End { pots, put, .. } => {
                quote.game_bytes += pots.capacity() * size_of::<Layer>();
                Self::End { pots, put }
            }
        })
    }
}

impl Decision {
    fn board_column(&self, game: &Game, river: Option<Card>) -> usize {
        river.map_or(0, |c| {
            c as usize - game.board.iter().filter(|&&b| b < c).count()
        }) * self.actions.len()
    }

    fn rows(&self, game: &Game, river: Option<Card>) -> std::ops::Range<usize> {
        let hands = game.hands[self.seat].len();
        let width = self.actions.len() * hands;
        let start = self.base as usize + self.board_column(game, river) * hands;
        start..start + width
    }
}

impl Game {
    /// At most two opening sizes plus an optional all-in per street, 128
    /// turn combos per seat and 2²⁰ candidate triples. The game, policy and
    /// one read must fit max_memory_mb (at most 128 MiB). Solver controls
    /// and report requests have no effect on a fixed strategy.
    pub fn new(spot: &ThreeSpot, cancel: &AtomicBool) -> Result<Self, String> {
        check(cancel)?;
        if spot.board.len() > 64 || spot.ranges.iter().any(|s| s.len() > 4096) {
            return Err("use at most 64 board bytes and 4096 bytes per range".into());
        }
        if spot.raise_cap != 0
            || spot.turn.iter().chain([&spot.river]).any(|m| {
                m.bet.len() + m.bet_chips.len() > 2
                    || !m.raise.is_empty()
                    || !m.raise_x.is_empty()
                    || !m.raise_chips.is_empty()
            })
        {
            return Err("use at most two opening sizes and no raises".into());
        }
        let board: [Card; 4] = parse_board(&spot.board)?
            .try_into()
            .map_err(|_| "expected a four-card turn")?;
        let (root, _) = build(spot)?;
        let mut hands = [Vec::new(), Vec::new(), Vec::new()];
        for (out, range) in hands.iter_mut().zip(&spot.ranges) {
            check(cancel)?;
            *out = parse_range(range, &board)?;
            if !(1..=128).contains(&out.len()) {
                return Err("each seat needs 1 to 128 positive turn combos".into());
            }
        }
        let combos = hands.each_ref().map(Vec::len);
        let candidates = combos.iter().product();
        if candidates > 1 << 20 {
            return Err("more than 1048576 candidate triples".into());
        }
        let mut quote = Quote {
            combos,
            candidates,
            policy_bytes: 0,
            workspace_bytes: inspect::workspace(combos),
            game_bytes: size_of::<Profile>()
                + hands
                    .iter()
                    .map(|v| v.capacity() * size_of::<Combo>())
                    .sum::<usize>(),
        };
        let tree = Branch::index(root, 1, &mut quote)?;
        let cap = spot.max_memory_mb.unwrap_or(128).min(128) << 20;
        let bytes = quote.game_bytes + quote.workspace_bytes + quote.policy_bytes;
        if bytes > cap {
            return Err(format!(
                "profile and one read need {bytes} bytes, limit {cap}"
            ));
        }
        let mut game = Self {
            board,
            pot: spot.pot,
            stacks: spot.stacks,
            hands,
            tree,
            quote,
            cap,
            prior: 0.,
        };
        game.prior = game.support(&game.weights(), None, None, cancel)?;
        if game.prior == 0. {
            return Err("no disjoint three-seat deal".into());
        }
        Ok(game)
    }

    pub fn quote(&self) -> Quote {
        self.quote
    }

    /// Fill each initially zero row in menu order, including off-policy
    /// lines. Every probability must be finite and the sum within 1e-12 of 1.
    pub fn profile(
        self,
        cancel: &AtomicBool,
        mut fill: impl FnMut(Info<'_>, &mut [f64]),
    ) -> Result<Profile, String> {
        check(cancel)?;
        let cells = self.quote.policy_bytes / size_of::<f64>();
        let mut policy = Vec::new();
        policy
            .try_reserve_exact(cells)
            .map_err(|_| "cannot allocate three-seat policy")?;
        policy.resize(cells, 0.);
        self.visit(&self.tree, None, &mut Vec::new(), &mut |d, river, line| {
            check(cancel)?;
            let rows = policy[d.rows(&self, river)].chunks_exact_mut(d.actions.len());
            for (hand, row) in self.hands[d.seat].iter().zip(rows) {
                if river.is_some_and(|card| hand.holds(card)) {
                    continue;
                }
                fill(
                    Info {
                        line,
                        seat: d.seat,
                        hand: hand.cards,
                        actions: &d.actions,
                    },
                    row,
                );
                check(cancel)?;
                if row.iter().any(|p| !(0.0..=1.0).contains(p))
                    || (row.iter().sum::<f64>() - 1.).abs() > 1e-12
                {
                    return Err("invalid three-seat policy row".into());
                }
            }
            Ok(())
        })?;
        check(cancel)?;
        Ok(Profile { game: self, policy })
    }

    fn visit(
        &self,
        node: &Branch,
        river: Option<Card>,
        line: &mut Vec<Step>,
        f: &mut impl FnMut(&Decision, Option<Card>, &[Step]) -> Result<(), String>,
    ) -> Result<(), String> {
        match node {
            Branch::Decision(d) => {
                f(d, river, line)?;
                for (&action, child) in d.actions.iter().zip(&d.children) {
                    line.push(Step::Act {
                        seat: d.seat,
                        action,
                    });
                    self.visit(child, river, line, f)?;
                    line.pop();
                }
            }
            Branch::River(next) => {
                for card in 0..52 {
                    if !self.board.contains(&card) {
                        line.push(Step::River(card));
                        self.visit(next, Some(card), line, f)?;
                        line.pop();
                    }
                }
            }
            Branch::End { .. } => {}
        }
        Ok(())
    }
}
