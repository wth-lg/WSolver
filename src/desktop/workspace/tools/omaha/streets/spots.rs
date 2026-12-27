use chop_solver::cards::Card;
use std::sync::atomic::AtomicBool;
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{Betting, Limits, TrainOptions, navigation::Explorer},
    },
    pot_limit::{Action, Game, Kind, Menu, Round, Street},
};

const TARGET: f64 = 0.1;
const BYTES: usize = 48 << 20;

#[derive(Clone)]
pub(super) struct Spot {
    pub game: Game,
    pub board: String,
    pub hands: [String; 2],
    pub title: &'static str,
    pub lesson: String,
    pub sizes: String,
    pub rounds: u32,
    pub target: f64,
    pub threads: usize,
    pub custom: bool,
    pub blocked: Vec<[Card; 4]>,
}

pub(super) fn round(oop: u8, ip: u8, raise: u8) -> Round {
    let menu = |pct| Menu {
        percent: if pct == 0 { vec![] } else { vec![pct] },
        all_in: false,
    };
    let mut round = Round {
        open: [menu(oop), menu(ip)],
        ..Default::default()
    };
    if raise != 0 {
        round.max_raises = 1;
        round.raise = [menu(raise), menu(raise)];
    }
    round
}

impl Spot {
    pub fn new(start: Street) -> Self {
        let base = Game {
            start,
            pot: 20,
            stacks: [30; 2],
            min_bet: 1,
            flop: Round::default(),
            turn: Round::default(),
            river: Round::default(),
        };
        match start {
            Street::Turn => Self {
                title: "Can queens call?",
                lesson: "Check, bet 100 and call. Compare the 2 of clubs with a queen that gives OOP three of a kind.".into(),
                game: Game {
                    pot: 100,
                    stacks: [150; 2],
                    turn: round(0, 100, 0),
                    river: round(0, 100, 0),
                    ..base
                },
                board: "KcTd7h4s".into(),
                hands: ["QhQdJh3s", "QcJs9s8c,KsKh9h8d"].map(String::from),
                sizes: "Only IP can bet, for the pot or the rest of IP’s stack if shorter. No raises.".into(),
                rounds: 4096,
                target: TARGET,
                threads: 2,
                custom: false,
                blocked: Vec::new(),
            },
            Street::Flop => Self {
                title: "Aces or a straight?",
                lesson: "Compare aces with 6–5 on this low flop. Bet 10 and call, then try a turn shove to see how rivers are averaged.".into(),
                game: Game {
                    flop: round(50, 0, 0),
                    turn: round(0, 100, 0),
                    river: round(100, 0, 0),
                    ..base
                },
                board: "2c3d4h".into(),
                hands: ["QsJs6d5d,AsAh8c7c", "QdJd6c5c,KsKh8d7d"].map(String::from),
                sizes: "OOP can bet half pot on the flop. IP can bet pot on the turn, OOP on the river. No raises.".into(),
                rounds: 256,
                target: TARGET,
                threads: 2,
                custom: false,
                blocked: Vec::new(),
            },
            Street::River => Self {
                title: "The shorter stack",
                lesson: "Check, bet 10 and raise to 50. IP can call for just 22 more. See who gets the unmatched chips back.".into(),
                game: Game {
                    stacks: [50, 32],
                    river: round(50, 50, 100),
                    ..base
                },
                board: "Ah7h2c3dKs".into(),
                hands: ["KhQhJcTc,AdAc6s5s", "9s8d7d7c,QdJs5c4c"].map(String::from),
                sizes: "Either seat can bet half pot. One pot-sized raise, capped by the raiser’s stack.".into(),
                rounds: 4096,
                target: TARGET,
                threads: 2,
                custom: false,
                blocked: Vec::new(),
            },
        }
    }

    pub fn solve(self, cancel: &AtomicBool) -> Result<Explorer, String> {
        let tree = Betting::new(&self.game, 128)
            .map_err(|_| "Over 128 betting nodes. Remove a size or raise.")?;
        // An entered size may be legal on just some lines. Reject it only if
        // it never appears anywhere in the bounded native tree.
        let mut offered = [[false; 3]; 3];
        for i in 0..tree.tree().node_count() {
            let node = tree.tree().node(i).unwrap();
            if let Kind::Decision(seat) = node.kind() {
                let row = &mut offered[node.board_len() - 3];
                for (action, _) in node.choices() {
                    match action {
                        Action::Bet(_) => row[seat] = true,
                        Action::RaiseTo(_) => row[2] = true,
                        _ => {}
                    }
                }
            }
        }
        for (i, r) in [&self.game.flop, &self.game.turn, &self.game.river]
            .into_iter()
            .enumerate()
        {
            let street = super::draft::STREETS[i];
            for (seat, menu) in r.open.iter().enumerate() {
                if !menu.percent.is_empty() && !offered[i][seat] {
                    let who = ["OOP", "IP"][seat];
                    return Err(format!(
                        "{street:?} {who} bets round to zero on every line. Increase the size or enter 0."
                    ));
                }
            }
            if r.max_raises > 0 && !offered[i][2] {
                return Err(format!(
                    "No legal raise on the {street:?}. Check the stacks and minimum raise, or enter 0."
                ));
            }
        }
        let options = deals::Options {
            threads: self.threads,
            max_bytes: 32 << 20,
        };
        let plan = deals::exact(
            &self.board,
            self.hands.each_ref().map(String::as_str),
            options,
            cancel,
        )?
        .ok_or("Stopped")?;
        let limits = Limits {
            threads: self.threads,
            max_bytes: BYTES,
            max_work: 10_000_000,
        };
        let train = TrainOptions {
            max_iterations: self.rounds,
            target_pct: Some(self.target),
            max_work: 200_000_000,
            max_bytes: BYTES,
            ..Default::default()
        };
        Explorer::solve(tree, plan, limits, train, cancel, |_| {})?.ok_or_else(|| "Stopped".into())
    }
}
