use super::{Branch, CLASSES, Policy, Prepared, storage};
use crate::table::{Action, Node, heads_up::class_index};
use chop_solver::{
    cards::{Card, card_name},
    equity::{COMBOS, combo_cards},
    range::Combo,
};
use std::{
    fmt::Write,
    sync::atomic::{AtomicBool, Ordering},
};

/// A closed preflop line on one physical board. All chip counts are ticks.
/// The big blind acts first. Both players have chips behind and pay no ante.
#[derive(Debug, PartialEq)]
pub struct Flop {
    pub node: usize,
    pub board: [Card; 3],
    pub big_blind: u32,
    pub oop: FlopRange,
    pub ip: FlopRange,
    /// Probability of the line before seeing any public cards.
    pub preflop_probability: f64,
    /// Probability of the same line given this flop, before rounding weights.
    pub probability: f64,
    /// Ordered, disjoint private deals with positive weight on this flop.
    pub positive_pairs: usize,
}

impl Flop {
    /// Total posted and wagered, converted to big blinds for [crate::Spot].
    pub fn pot_bb(&self) -> f32 {
        ((f64::from(self.oop.paid) + f64::from(self.ip.paid)) / f64::from(self.big_blind)) as f32
    }

    /// Effective stack remaining in big blinds for [crate::Spot].
    pub fn stack_bb(&self) -> f32 {
        (f64::from(self.oop.behind.min(self.ip.behind)) / f64::from(self.big_blind)) as f32
    }
}

#[derive(Debug, PartialEq)]
pub struct FlopRange {
    /// Original seat index.
    pub seat: usize,
    pub paid: u32,
    pub behind: u32,
    /// Own action factors divided by this seat's largest supported factor.
    /// Combine disjoint hands by multiplying their weights.
    pub combos: Vec<Combo>,
}

impl FlopRange {
    fn new(node: Node<'_>, seat: usize, hands: &[Hand]) -> Result<Self, &'static str> {
        let supported = hands.iter().filter(|h| h.paired);
        let max = supported.clone().map(|h| h.factor).fold(0., f64::max);
        let mut combos = storage(supported.clone().count())?;
        for h in supported {
            let weight = (h.factor / max) as f32;
            if !weight.is_normal() {
                return Err("positive flop weight is too small for f32");
            }
            combos.push(Combo {
                cards: h.cards,
                weight,
            });
        }
        let paid = node.bets()[seat];
        Ok(Self {
            seat,
            paid,
            behind: node.tree.stacks[seat] - paid,
            combos,
        })
    }

    /// Explicit physical hands for the corresponding [crate::Spot] range.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for hand in &self.combos {
            if !text.is_empty() {
                text.push(',');
            }
            let [a, b] = hand.cards.map(card_name);
            write!(text, "{a}{b}:{:?}", hand.weight).unwrap();
        }
        text
    }
}

struct Hand {
    mask: u64,
    cards: [Card; 2],
    factor: f64,
    paired: bool,
}

impl Prepared<'_> {
    /// Replay seat/action pairs on this policy's original tree. The preflop
    /// EV still assumes a checkdown. Use the ranges in a separate Compact
    /// study with the same board and a caller-selected menu.
    ///
    /// Rejects unsupported lines, underflow and starting weights outside
    /// Compact’s relative precision limit. Check the final spot with
    /// [crate::postflop::Preflight] before training.
    ///
    /// At most 1,176 hands per seat and 1,176² overlap checks. No runouts
    /// or joint deals are stored. Cancellation returns `Ok(None)`.
    pub fn flop(
        &mut self,
        policy: &Policy<'_>,
        line: &[(usize, Action)],
        board: [Card; 3],
        cancel: &AtomicBool,
    ) -> Result<Option<Flop>, &'static str> {
        self.check_policy(policy)?;
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let mut dead = 0u64;
        for c in board {
            if c >= 52 || dead & (1 << c) != 0 {
                return Err("expected three distinct flop cards in the deck");
            }
            dead |= 1 << c;
        }
        // Preserve positive support independently of floating-point underflow
        // when several tiny action probabilities are multiplied in reach.
        let mut possible = [[true; CLASSES]; 2];
        let mut node = self.tree.root();
        for &(seat, action) in line {
            let child = node.play(seat, action)?;
            let branch = Branch::new(node).expect("legal action at a decision");
            let column = child.index() - branch.first;
            for (live, row) in possible[seat].iter_mut().zip(branch.rows(policy)) {
                *live &= row[column] > 0.;
            }
            node = child;
        }
        if node.actor().is_some() {
            return Err("preflop betting is incomplete");
        }
        if node.state().active.count_ones() != 2 {
            return Err("a flop study needs two live seats with chips behind");
        }
        let Some(reach) = self.reach(policy, node.index(), cancel)? else {
            return Ok(None);
        };
        let mut hands = [storage(COMBOS)?, storage(COMBOS)?];
        for id in 0..COMBOS {
            let cards @ [a, b] = combo_cards(id);
            let mask = (1u64 << a) | (1u64 << b);
            if mask & dead != 0 {
                continue;
            }
            let class = class_index(id).expect("native combo");
            for seat in 0..2 {
                if possible[seat][class] {
                    hands[seat].push(Hand {
                        cards,
                        mask,
                        factor: reach.factors[seat][class],
                        paired: false,
                    });
                }
            }
        }

        let [left, right] = &mut hands;
        let mut positive_pairs = 0;
        let mut mass = 0.;
        for a in left {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let mut row = 0.;
            for b in right.iter_mut().filter(|b| a.mask & b.mask == 0) {
                let weight = a.factor * b.factor;
                if !weight.is_normal() {
                    return Err("positive preflop deal weight is too small");
                }
                row += weight;
                positive_pairs += 1;
                a.paired = true;
                b.paired = true;
            }
            mass += row;
        }
        if positive_pairs == 0 {
            return Err("no compatible hands take this line on this flop");
        }
        // Uniform prior over all ordered pairs outside the flop, including
        // those that assign zero probability to the chosen line.
        let probability = mass / ((49 * 48 / 2) * (47 * 46 / 2)) as f64;
        if !probability.is_normal() || !reach.probability.is_normal() {
            return Err("positive line probability is too small");
        }

        let ip = self.tree.button;
        let oop = 1 - ip;
        let big_blind = self.tree.root().bets()[oop];
        let oop = FlopRange::new(node, oop, &hands[oop])?;
        let ip = FlopRange::new(node, ip, &hands[ip])?;
        // Match Compact's joint skew bound after f32 conversion, even if
        // the two lightest combos block each other.
        let min =
            |range: &FlopRange| f64::from(range.combos.iter().map(|h| h.weight).fold(1., f32::min));
        if min(&oop) * min(&ip) < f64::from(1e-12_f32).powi(2) {
            return Err("combined hand weights are too small for Compact");
        }
        Ok((!cancel.load(Ordering::Relaxed)).then_some(Flop {
            node: node.index(),
            board,
            big_blind,
            oop,
            ip,
            preflop_probability: reach.probability,
            probability,
            positive_pairs,
        }))
    }
}

#[test]
fn only_compatible_aces_reach_the_flop() {
    use crate::table::{Action::*, Game, Menu, Tree};
    use chop_solver::cards::parse_card;
    let game = Game {
        stacks: vec![16, 24],
        button: 1,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: false,
        raises: vec![Menu {
            to: vec![5],
            all_in: false,
        }],
    };
    let tree = Tree::new(&game, super::MAX_NODES).unwrap();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let mut prepared = Prepared::new(&tree, &pool, &cancel).unwrap().unwrap();
    // Button opens AA half the time. The big blind only calls with AKs.
    let policy = prepared
        .policy(|node| {
            let mut rows = [1., 0.].repeat(CLASSES);
            if node.actor() == Some(1) {
                rows[..2].copy_from_slice(&[0.5, 0.5]);
            } else {
                rows[2..4].copy_from_slice(&[0., 1.]);
            }
            rows
        })
        .unwrap();
    let board = ["As", "Kd", "2h"].map(|s| parse_card(s).unwrap());
    let flop = prepared
        .flop(&policy, &[(1, RaiseTo(5)), (0, Call)], board, &cancel)
        .unwrap()
        .unwrap();
    // Only AcKc vs AdAh and AhKh vs AcAd remain. AcAh blocks both callers.
    assert_eq!(flop.positive_pairs, 2);
    assert_eq!(flop.ip.combos.len(), 2);
    assert_eq!(flop.oop.seat, 0);
    assert_eq!(flop.preflop_probability, 6. / 1_624_350.);
    assert_eq!(flop.probability, 1. / 1_271_256.);
    assert_eq!((flop.pot_bb(), flop.stack_bb()), (5., 5.5));
}
