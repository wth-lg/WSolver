use std::sync::atomic::AtomicBool;
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{Betting, Limits, TrainOptions, navigation::Explorer},
    },
    pot_limit::{Game, Menu, Round, Street},
};

pub(super) const TARGET: f64 = 0.1;
const BYTES: usize = 48 << 20;

#[derive(Clone)]
pub(super) struct Spot {
    pub game: Game,
    pub board: &'static str,
    pub hands: [&'static str; 2],
    pub title: &'static str,
    pub lesson: &'static str,
    pub sizes: &'static str,
    pub rounds: u32,
}

fn round(oop: u8, ip: u8, raises: bool) -> Round {
    let menu = |pct| Menu {
        percent: if pct == 0 { vec![] } else { vec![pct] },
        all_in: false,
    };
    let mut round = Round {
        open: [menu(oop), menu(ip)],
        ..Default::default()
    };
    if raises {
        round.max_raises = 1;
        round.raise = [menu(100), menu(100)];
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
                lesson: "Check, bet 100 and call. Compare the 2 of clubs with a queen that gives OOP three of a kind.",
                game: Game {
                    pot: 100,
                    stacks: [150; 2],
                    turn: round(0, 100, false),
                    river: round(0, 100, false),
                    ..base
                },
                board: "KcTd7h4s",
                hands: ["QhQdJh3s", "QcJs9s8c,KsKh9h8d"],
                sizes: "Only IP can bet, for the pot or the rest of IP’s stack if shorter. No raises.",
                rounds: 4096,
            },
            Street::Flop => Self {
                title: "Aces or a straight?",
                lesson: "Compare aces with 6–5 on this low flop. Bet 10 and call, then try a turn shove to see how rivers are averaged.",
                game: Game {
                    flop: round(50, 0, false),
                    turn: round(0, 100, false),
                    river: round(100, 0, false),
                    ..base
                },
                board: "2c3d4h",
                hands: ["QsJs6d5d,AsAh8c7c", "QdJd6c5c,KsKh8d7d"],
                sizes: "OOP can bet half pot on the flop. IP can bet pot on the turn, OOP on the river. No raises.",
                rounds: 256,
            },
            Street::River => Self {
                title: "The shorter stack",
                lesson: "Check, bet 10 and raise to 50. IP can call for just 22 more. See who gets the unmatched chips back.",
                game: Game {
                    stacks: [50, 32],
                    river: round(50, 50, true),
                    ..base
                },
                board: "Ah7h2c3dKs",
                hands: ["KhQhJcTc,AdAc6s5s", "9s8d7d7c,QdJs5c4c"],
                sizes: "Either seat can bet half pot. One pot-sized raise, capped by the raiser’s stack.",
                rounds: 4096,
            },
        }
    }

    pub fn solve(self, cancel: &AtomicBool) -> Result<Explorer, String> {
        let options = deals::Options {
            threads: 2,
            max_bytes: 32 << 20,
        };
        let plan = deals::exact(self.board, self.hands, options, cancel)?.ok_or("Stopped")?;
        let limits = Limits {
            threads: 2,
            max_bytes: BYTES,
            max_work: 10_000_000,
        };
        let train = TrainOptions {
            max_iterations: self.rounds,
            target_pct: Some(TARGET),
            max_work: 200_000_000,
            max_bytes: BYTES,
            ..Default::default()
        };
        Explorer::solve(
            Betting::new(&self.game, 128)?,
            plan,
            limits,
            train,
            cancel,
            |_| {},
        )?
        .ok_or_else(|| "Stopped".into())
    }
}
