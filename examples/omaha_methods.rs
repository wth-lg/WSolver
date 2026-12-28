//! Run with no arguments for a short CSV, or use
//! `cargo run --locked --release --example omaha_methods -- screen 8 256 0.01 3`.
//! Groups are quick, screen, holdout and deck. The last three numbers are
//! maximum rounds, target gap as a percentage of pot, and repetitions.
//! A zero target requests the full horizon unless the measured gap is zero.

use std::{env, time::Instant};
use wsolver::equity::omaha::river::{self, Control, Options, Schedule, Spot};

const METHODS: [(&str, Option<Schedule>); 7] = [
    ("Quick", None),
    ("DCFR+", Some(Schedule::DcfrPlus)),
    ("DCFR", Some(Schedule::Dcfr)),
    ("CFR+", Some(Schedule::CfrPlus)),
    ("Stock", Some(Schedule::Stock)),
    ("HS15", Some(Schedule::Hs15)),
    ("HS30", Some(Schedule::Hs30)),
];

struct Case(&'static str, [&'static str; 2], f64, &'static [f64], bool);

const THREE: &[f64] = &[0.33, 0.5, 1.];
const QUICK: &[Case] = &[Case(
    "KcTd7h4s2c",
    [
        "QhQdJh3s:0.5,KdKh5c5d:0.4,Jc9c8h6d,KcKs4h9d",
        "KhKs9h8d:0.7,QcJs9s8c,AcAd6d6s:0.3",
    ],
    60.,
    &[0.33, 0.75, 1.],
    false,
)];
const SCREEN: &[Case] = &[
    Case("2c7d9hJsQs", ["AcAd*", "KcKd*"], 75., &[0.33, 0.75], false),
    Case("4h5h7h8c8d", ["Ah2h*", "8sAs*"], 100., THREE, false),
    Case("AdTh9d3c3s", ["KcQc*", "AhJc*"], 100., &[1.], true),
    Case("QcQsJc7c2h", ["AcKh*", "Kc9c*"], 45., THREE, false),
    Case("5s4s3h2cKd", ["KhQh6d*", "Ac7c3d*"], 100., THREE, false),
    Case("AsAh9s8s3h", ["9h9c*", "KsQs*"], 80., THREE, true),
];
const HOLDOUT: &[Case] = &[
    Case("5c6d7cQdJh", ["Qc*", "Kh*"], 100., THREE, false),
    Case("2s8sJdJcKs", ["As*", "JhJs*"], 90., &[0.5, 1.], false),
    Case("4d5d6c8cAc", ["KhQh*", "Tc*"], 60., THREE, true),
    Case(
        "9cTdJhQs3d",
        [
            "Kh*",
            "AcAsKd2d:0.15,8c7hJdJs:0.75,KsKc4s5s:0.5,QhQd6s3h:1e-8",
        ],
        100.,
        THREE,
        false,
    ),
];
const DECK: &[Case] = &[
    Case("2c7d9hJsQs", ["*", "*"], 100., THREE, false),
    Case("9s8s7s6d3d", ["*", "*"], 100., THREE, false),
];

fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let arg = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.to_owned());
    let group = arg(0, "quick");
    let cases = match group.as_str() {
        "quick" => QUICK,
        "screen" => SCREEN,
        "holdout" => HOLDOUT,
        "deck" => DECK,
        _ => return Err("Choose quick, screen, holdout or deck.".into()),
    };
    let options = Options {
        threads: arg(1, "8").parse().map_err(|_| "invalid worker count")?,
        max_iterations: arg(2, "256")
            .parse()
            .map_err(|_| "invalid maximum rounds")?,
        target_pct: arg(3, "0.01").parse().map_err(|_| "invalid target")?,
    };
    let repeats: usize = arg(4, "1")
        .parse()
        .map_err(|_| "invalid repetition count")?;
    if args.len() > 5 || !(1..=50).contains(&repeats) {
        return Err(
            "usage: omaha_methods [GROUP [WORKERS [ROUNDS [TARGET_PCT [REPEATS_1_TO_50]]]]]".into(),
        );
    }
    println!(
        "group,board,rep,method,workers,limit,target_pct,path,sizes,pairs,stop,rounds,gap_pct,oop,ip,seconds"
    );
    for (i, &Case(board, ranges, stack, bet_fractions, ip_only)) in cases.iter().enumerate() {
        let spot = Spot {
            board,
            ranges,
            stack,
            bet_fractions,
            ip_only,
            pot: 100.,
        };
        let plan = river::plan(spot, options.max_iterations)?;
        for rep in 0..repeats {
            // Rotate the first method to reduce order effects across repeats.
            for j in 0..METHODS.len() {
                let (name, schedule) = METHODS[(i + rep * 3 + j) % METHODS.len()];
                let start = Instant::now();
                let x = river::solve_controlled(
                    spot,
                    options,
                    Control {
                        schedule,
                        ..Control::default()
                    },
                    |_| {},
                )?
                .ok_or("cancelled")?;
                let seconds = start.elapsed().as_secs_f64();
                println!(
                    "{group},{board},{rep},{name},{},{},{},{:?},{},{},{:?},{},{:.12},{:.12},{:.12},{seconds:.9}",
                    options.threads,
                    options.max_iterations,
                    options.target_pct,
                    plan.traversal,
                    plan.sizes,
                    x.matchups,
                    x.stopped,
                    x.iterations,
                    x.exploitability_pct,
                    x.ev[0],
                    x.ev[1]
                );
            }
        }
    }
    Ok(())
}
