//! Time exact heads-up Omaha training on prepared games.
//! Run `cargo run --locked --release --example omaha_sweep`.
//! Pass a repeat count after `--` to average more solves per row.
//! Pass `--methods` before that count for nine rules on the same deals.
//! For example, `cargo run --locked --release --example omaha_sweep -- --methods 3`.
#[path = "common/omaha.rs"]
mod comparison;
#[path = "omaha_sweep/methods.rs"]
mod methods;
use std::{hint::black_box, time::Instant};
use wsolver::{
    equity::omaha::{
        deals,
        postflop::{Betting, Limits, Prepared, TrainOptions},
    },
    pot_limit::{Game, Menu, Round, Street},
};

const LESSON: [&str; 2] = [
    "KhKs9h8d,AdAc9d8s,JhJc9s8c,6d5dQh3s",
    "QdQcAs6c,TcTh2h9c,AhKd3cJd,7c8h5s3d",
];
const BLUFF: [&str; 2] = ["QhQdJh3s", "KhKs9h8d,QcJs9s8c"];
const WEIGHTED: [&str; 2] = [
    "KhKs9h8d:0.1,AdAc9d8s:0.5,JhJc9s8c:0.05,6d5dQh3s:0.33",
    "QdQcAs6c:0.8,TcTh2h9c:0.13,AhKd3cJd:0.7,7c8h5s3d:0.04",
];

fn menu(p: &[u8]) -> Menu {
    Menu {
        percent: p.to_vec(),
        all_in: false,
    }
}

fn round(oop: &[u8], ip: &[u8], raise: &[u8]) -> Round {
    Round {
        open: [menu(oop), menu(ip)],
        raise: [menu(raise), menu(raise)],
        max_raises: u8::from(!raise.is_empty()),
    }
}

fn setup(case: &str) -> Result<(Betting, deals::Plan), String> {
    let mut rules = Game {
        start: Street::River,
        pot: 100,
        stacks: [500; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: Round::default(),
        river: Round::default(),
    };
    let solo = round(&[], &[100], &[]);
    let mut board = "KcTd7h4s2c";
    let mut ranges = LESSON;
    match case {
        "field" => {
            rules.river = round(&[33, 67, 100], &[50, 100], &[50, 100]);
            ranges = methods::FIELD;
        }
        "bluff" => {
            rules.river = solo;
            ranges = BLUFF;
        }
        "menu" => rules.river = round(&[50, 100], &[], &[]),
        "bets" => rules.river = round(&[25, 50, 75, 100], &[50, 75, 100], &[]),
        "raise" => {
            rules.river = round(&[33, 75, 100], &[25, 50, 100], &[50, 100]);
            ranges = WEIGHTED;
        }
        "turn" => {
            rules.start = Street::Turn;
            board = "KcTd7h4s";
            rules.turn = solo.clone();
            rules.river = solo;
            ranges = BLUFF;
        }
        "both" => {
            rules.start = Street::Turn;
            board = "KcTd7h4s";
            rules.turn = round(&[50], &[75], &[]);
            rules.river = round(&[33, 75], &[100], &[]);
            ranges = WEIGHTED;
        }
        "flop" => {
            rules.start = Street::Flop;
            board = "KcTd7h";
            rules.stacks = [150; 2];
            rules.flop = solo.clone();
            rules.turn = solo.clone();
            rules.river = solo;
            ranges = BLUFF;
        }
        "shallow" => {
            rules.stacks = [74, 120];
            rules.river = round(&[25, 75, 100], &[33, 75], &[100]);
            ranges = WEIGHTED;
        }
        "deep" => {
            rules.start = Street::Turn;
            board = "KcTd7h4s";
            rules.pot = 220;
            rules.stacks = [810; 2];
            rules.turn = round(&[50], &[33], &[100]);
            rules.river = round(&[50], &[33], &[]);
            ranges = BLUFF;
        }
        _ => return Err(format!("Unknown case {case}")),
    }
    let deals = deals::exact(board, ranges, Default::default(), &false.into())?.unwrap();
    let betting = Betting::new(&rules, 4096)?;
    Ok((betting, deals))
}

// Case, fixed rounds and goal as a percentage of the starting pot.
const CASES: [(&str, u32, f64); 9] = [
    ("bluff", 16_384, 0.001),
    ("menu", 8192, 0.001),
    ("bets", 4096, 0.001),
    ("raise", 2048, 0.01),
    ("turn", 2048, 0.01),
    ("both", 192, 0.1),
    ("flop", 64, 0.5),
    ("shallow", 4096, 0.01),
    ("deep", 256, 0.05),
];

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).peekable();
    let compare = args.next_if(|a| a == "--methods").is_some();
    let repeats = args.next().map_or(Some(1), |s| s.parse::<u32>().ok());
    let Some(repeats @ 1..=100) = repeats.filter(|_| args.next().is_none()) else {
        return Err("Use [--methods] [repeat count from 1 to 100].".into());
    };
    if compare {
        return methods::run(repeats);
    }
    let cancel = false.into();
    println!(
        "game,workers,order,max_rounds,goal_pct,nodes,deals,cells,bytes,work,stop,rounds,gap_pct,mean_ns"
    );
    for (name, rounds, goal) in CASES {
        let (betting, deals) = setup(name)?;
        for threads in 1..=2 {
            // Skip the second pool on small cases. Its scheduling cost can dominate.
            if threads == 2 && !matches!(name, "both" | "flop" | "deep") {
                continue;
            }
            let limits = Limits {
                threads,
                ..Default::default()
            };
            let game = Prepared::new(&betting, &deals, limits, &cancel)?.unwrap();
            for alternating in [true, false] {
                let order = if alternating {
                    "alternating"
                } else {
                    "simultaneous"
                };
                for target_pct in [None, Some(goal)] {
                    let max_iterations = if target_pct.is_some() {
                        4 * rounds
                    } else {
                        rounds
                    };
                    let options = TrainOptions {
                        max_iterations,
                        target_pct,
                        ..Default::default()
                    };
                    let estimate = if alternating {
                        game.train_alternating_estimate(options)?
                    } else {
                        game.train_estimate(options)?
                    };
                    let train = || {
                        if alternating {
                            game.train_alternating(options, &cancel, |_| {})
                        } else {
                            game.train(options, &cancel, |_| {})
                        }
                    };
                    // Warm up once. Each timed solve starts again from uniform play.
                    let (stop, iterations, gap) = {
                        let sample = train()?.unwrap();
                        (sample.stopped, sample.iterations, sample.report.gap_pct)
                    };
                    let start = Instant::now();
                    for _ in 0..repeats {
                        black_box(train()?.unwrap());
                    }
                    let elapsed = start.elapsed().as_nanos() / u128::from(repeats);
                    let target = target_pct.map(|x| x.to_string()).unwrap_or_default();
                    println!(
                        "{name},{threads},{order},{max_iterations},{target},{},{},{},{},{},{stop:?},{iterations},{gap},{elapsed}",
                        game.tree().node_count(),
                        deals.worlds().len(),
                        game.stats().cells,
                        estimate.total_bytes,
                        estimate.work
                    );
                }
            }
        }
    }
    Ok(())
}
