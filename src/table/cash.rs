//! A fixed six-seat cash example. All prices are in ticks, two per big blind.
//! The only decision priced is BB's reply to the button's flop bet.

use super::{
    Action::{self, *},
    Game, Menu, Tree,
    deals::streets::{self as deals, Street},
    streets,
};
use chop_solver::{cards::parse_card, equity::combo_index};
use std::sync::atomic::{AtomicBool, Ordering};

const BTN: usize = 3;
const BB: usize = 5;

/// Equal prior weights within each seat, in UTG, HJ, CO, BTN, SB, BB order.
pub const RANGES: [&str; 6] = [
    "KcJc,KdJd",
    "2c2d",
    "3c3d",
    "AhKc,AhKd,JcTc,JdTd",
    "4c4d",
    "QcQd",
];
/// After UTG folds, every other seat takes its listed action with certainty.
pub const PREFLOP: [(usize, Action); 6] = [
    (0, Fold),
    (1, Fold),
    (2, Fold),
    (BTN, RaiseTo(5)),
    (4, Fold),
    (BB, Call),
];
pub const FLOP: &str = "As 9h 7h";
pub const BET: u32 = 6;

/// UTG folds the named suit 4/5 of the time and the other suit 1/5.
/// The remaining probability opens to five ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldPattern {
    ClubsOften,
    DiamondsOften,
}

pub fn game() -> Game {
    Game {
        stacks: vec![200; 6],
        button: BTN,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![Menu {
            to: vec![5],
            all_in: false,
        }],
        allow_limps: false,
    }
}

/// BB net prices include the original blinds and all later payments.
/// Equity counts half a tie. Net prices use actual odd-tick awards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SixMax {
    pub pattern: FoldPattern,
    /// Preflop payments including the folded small blind.
    pub committed: [u32; 6],
    pub deals: usize,
    pub outcomes: usize,
    /// P(preflop line | flop).
    pub line_probability: f64,
    /// P(flop | preflop line), with the three cards in any order.
    pub flop_probability: f64,
    /// Against the entire button range reaching the flop, before betting.
    pub checkdown_equity: f64,
    pub checkdown_net: f64,
    /// P(button bets | line, flop, BB checks).
    pub bet_probability: f64,
    /// All following values condition on the bet.
    pub equity_facing_bet: f64,
    pub fold_net: f64,
    pub call_net: f64,
    /// Chance of Td on the turn, and of Td then 5s in that order.
    pub td_turn: f64,
    pub td_then_5s: f64,
}

impl SixMax {
    /// Extra ticks earned by calling instead of folding at the decision.
    pub fn call_minus_fold(&self) -> f64 {
        self.call_net - self.fold_net
    }

    pub fn best_reply(&self) -> Action {
        if self.call_net > self.fold_net {
            Call
        } else {
            Fold
        }
    }
}

/// BB checks. BTN bets [BET] with AhKc and JdTd and checks the other hands.
/// A check or call runs out every legal turn and river without further bets.
/// Uses one or two ranking workers and at most 1 MiB of scenario payload.
/// Cancellation returns `Ok(None)`.
pub fn six_max(
    pattern: FoldPattern,
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<SixMax>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if !(1..=2).contains(&threads) {
        return Err("Use one or two ranking workers.".into());
    }
    let boards = [(FLOP, 1.)];
    let size = deals::estimate(&RANGES, &boards)?;
    if size.scenario_bytes > 1 << 20 {
        return Err("Six-seat example exceeds its scenario budget.".into());
    }
    let game = game();
    let tree = Tree::new(&game, 128)?;
    let frequent_fold = match pattern {
        FoldPattern::ClubsOften => combo_index(parse_card("Kc")?, parse_card("Jc")?),
        FoldPattern::DiamondsOften => combo_index(parse_card("Kd")?, parse_card("Jd")?),
    } as u16;
    let Some(post) =
        tree.condition(&RANGES, &PREFLOP, &boards, threads, cancel, |node, hand| {
            let seat = node.actor().unwrap();
            let fold = if hand == frequent_fold { 0.8 } else { 0.2 };
            node.choices().map(move |(action, _)| {
                let p = match (seat, action) {
                    (0, Fold) => fold,
                    (0, RaiseTo(5)) => 1. - fold,
                    _ => f64::from(action == PREFLOP[seat].1),
                };
                (action, p)
            })
        })?
    else {
        return Ok(None);
    };

    let menu = streets::Postflop {
        flop: vec![Menu {
            to: vec![BET],
            all_in: false,
        }],
        ..Default::default()
    };
    let flop = streets::Tree::after_preflop(&game, &menu, &PREFLOP, 16)?;
    let button = flop.root().play(BB, Check)?;
    let checked = button.play(BTN, Check)?;
    let facing = button.play(BTN, RaiseTo(BET))?;
    let folded = facing.play(BB, Fold)?;
    let called = facing.play(BB, Call)?;
    let td = parse_card("Td")?;
    let five = parse_card("5s")?;
    let bets = [
        combo_index(parse_card("Ah")?, parse_card("Kc")?) as u16,
        combo_index(parse_card("Jd")?, td) as u16,
    ];

    // The two fold weights differ by a factor of four. Count in units of
    // the smallest scenario mass so integer tick totals stay exact.
    let unit = post
        .scenarios
        .iter()
        .map(|d| d.probability)
        .fold(f64::INFINITY, f64::min);
    let mut total = 0.;
    let mut equity = 0.;
    let mut net = 0.;
    let mut bets_seen = 0.;
    let mut bet_equity = 0.;
    let mut call = 0.;
    let mut td_turn = 0.;
    let mut td_then_5s = 0.;
    for deal in &post.scenarios {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let p = deal.probability / unit;
        let ranks = deal.ranks();
        let share = match ranks[BB].cmp(&ranks[BTN]) {
            std::cmp::Ordering::Greater => 1.,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Less => 0.,
        };
        total += p;
        equity += p * share;
        net += p * checked.settle(ranks)?.net[BB] as f64;
        if bets.contains(&deal.combos()[BTN]) {
            bets_seen += p;
            bet_equity += p * share;
            call += p * called.settle(ranks)?.net[BB] as f64;
            let board = deal.board(Street::River);
            if board[3] == td {
                td_turn += p;
                if board[4] == five {
                    td_then_5s += p;
                }
            }
        }
    }
    if bets_seen == 0. {
        return Err("The button never bets on this flop.".into());
    }

    // Every starting combo avoids this flop. All six hands stay out of the deck.
    let left = 52 - RANGES.len() * 2;
    Ok(Some(SixMax {
        pattern,
        committed: flop.root().committed().try_into().unwrap(),
        deals: post.legal / size.runouts_per_match,
        outcomes: post.scenarios.len(),
        line_probability: post.line_probability,
        flop_probability: 6. / (left * (left - 1) * (left - 2)) as f64,
        checkdown_equity: equity / total,
        checkdown_net: net / total,
        bet_probability: bets_seen / total,
        equity_facing_bet: bet_equity / bets_seen,
        // The button is uncontested. No hidden ranks affect its payout.
        fold_net: folded.settle(&[0; 6])?.net[BB] as f64,
        call_net: call / bets_seen,
        td_turn: td_turn / bets_seen,
        td_then_5s: td_then_5s / bets_seen,
    }))
}
