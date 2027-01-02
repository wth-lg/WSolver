//! Run with `demo`, `duel`, `copy [duel]` or `open FILE`. Use - for standard input.
//! A linked study fixes each earlier strategy. It never trains an
//! earlier decision against bets from a later street.
#[path = "linked_board/compare.rs"]
mod compare;
#[path = "linked_board/joint.rs"]
mod joint;
#[path = "linked_board/practice.rs"]
mod practice;
use chop_solver::{
    cards::{card_name, parse_board, parse_card},
    equity::combo_index,
};
use std::{
    env,
    fs::File,
    io::{self, Read},
    sync::atomic::AtomicBool,
};
use wsolver::{
    postflop::update::Predictive,
    table::{
        Action::{Call, Check, Fold, RaiseTo},
        Game, Menu,
        external::{
            Options, Refit, Rule, Schedule, Study,
            board::{Algorithm, BoardStudy, Config, RoundSetup},
        },
        streets::{Level, Size},
    },
};

const USAGE: &str = "Use joint, demo [workers], duel [workers], copy [duel], open FILE [workers], compare, or practice [set [decision [FILE]]]. Use - to read standard input. Or compare [series seats [board number]].";

fn example() -> Result<BoardStudy, String> {
    let preflop = Study {
        game: Game {
            stacks: vec![200; 6],
            button: 3,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: [5, 20, 48, 110]
                .map(|size| Menu {
                    to: vec![size],
                    all_in: false,
                })
                .to_vec(),
            allow_limps: true,
        },
        line: vec![RaiseTo(5), Fold, Fold, Fold, Fold, RaiseTo(20), RaiseTo(48)],
        schedule: Schedule {
            opening: Options {
                batches: 64,
                max_memory_mb: 640,
                ..Options::default()
            },
            refit: Refit::Thin,
            reply_rule: Rule::Linear,
            reply_batches: 256,
        },
    };
    let round = |rule, moves| RoundSetup {
        levels: [Size::Pot(5000), Size::Times(250)]
            .map(|s| Level {
                common: vec![s],
                overrides: vec![],
            })
            .to_vec(),
        config: Config {
            batches: 1024,
            draws: 16,
            threads: 8,
            max_memory_mb: 512,
            rule,
        },
        moves,
    };
    Ok(BoardStudy {
        preflop,
        close: Call,
        board: parse_board("Qs8h3c4sJd")?,
        example: [parse_card("Kc")?, parse_card("Qd")?],
        rounds: vec![
            round(Rule::Linear.into(), vec![Check, RaiseTo(49), Call]),
            round(Rule::Linear.into(), vec![Check, Check]),
            round(Algorithm::Predictive(Predictive::Half), vec![RaiseTo(98)]),
        ],
    })
}

fn duel() -> Result<BoardStudy, String> {
    let mut d = example()?;
    d.preflop.game.stacks = vec![200; 2];
    d.preflop.game.button = 0;
    d.preflop.line = vec![RaiseTo(5)];
    d.rounds[0].moves = vec![Check, Check];
    d.rounds[1].config.rule = Algorithm::Stock;
    d.rounds[2].moves.clear();
    Ok(d)
}

fn read(path: &str) -> Result<BoardStudy, String> {
    let reader: Box<dyn Read> = if path == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(path).map_err(|e| e.to_string())?)
    };
    let mut buf = Vec::new();
    reader
        .take(BoardStudy::MAX_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    BoardStudy::from_json(&buf)
}

fn replay(study: &BoardStudy) -> Result<(), String> {
    study.validate()?;
    let stop = &AtomicBool::new(false);
    let s = &study.preflop;
    let pre = s
        .schedule
        .solve(&s.game, &s.line, stop, |_, _| {})?
        .ok_or("Preflop stopped.")?;
    let path = study
        .rebuild(&pre.reply, stop, |_, _| {})?
        .ok_or("Board study stopped.")?;
    let id = combo_index(study.example[0], study.example[1]);
    let bb = f64::from(s.game.big_blind);
    println!("Earlier play stays fixed. Each street assumes no betting on later cards. No rake.");
    let full = s.game.stacks.len() == 2;
    let scope = if full {
        "Full prices for the fitted strategies. Training can still change them."
    } else {
        "SE covers pricing draws only."
    };
    println!(
        "Example {} at each seat separately. Net and from here in bb. {scope}",
        study.example.map(card_name).concat()
    );
    for (stage, row) in path.iter().enumerate() {
        let fit = &row.fit;
        let board = fit.policy().board();
        let name = board
            .cards()
            .iter()
            .copied()
            .map(card_name)
            .collect::<String>();
        let config = study.rounds[stage].config;
        let draws = (config.batches * 4).max(128);
        let coverage = if full {
            let n = board.checkdowns().len();
            format!(
                "{n} public finish{} before hand removal",
                if n == 1 { "" } else { "es" }
            )
        } else {
            format!("{draws} price draws")
        };
        println!(
            "\n{name}  {:?}  {} batches  {coverage}",
            config.rule, config.batches
        );
        for &index in &row.path {
            let node = board.tree().node(index).ok_or("Missing node.")?;
            let Some(actor) = node.actor() else {
                continue;
            };
            let pot = node.committed().iter().map(|&x| f64::from(x)).sum::<f64>() / bb;
            let spent = f64::from(node.committed()[actor]) / bb;
            let report = if full {
                fit.price_all(index, stop)?
            } else {
                fit.analyze(index, 0, draws, stop)?
            }
            .ok_or("Pricing stopped.")?;
            println!("Seat {}  pot {pot:.2} bb  paid {spent:.2} bb", actor + 1);
            let hand = report.hand(id);
            for (i, &action) in report.actions.iter().enumerate() {
                let child = node.play(actor, action)?;
                let extra = f64::from(child.committed()[actor] - node.committed()[actor]) / bb;
                let range = report.range.strategy()[i] * 100.;
                let label = match action {
                    RaiseTo(to) if node.bets().iter().all(|&b| b == 0) => {
                        format!("Bet {:.2} bb", f64::from(to) / bb)
                    }
                    RaiseTo(to) => format!("Raise to {:.2} bb", f64::from(to) / bb),
                    _ => format!("{action:?}"),
                };
                print!("  {label}  add {extra:.2} bb  range {range:.4}%");
                if let Some(r) = hand
                    && let Some(price) = r.price(i)
                {
                    let frequency = r.strategy()[i] * 100.;
                    let net = price.ticks / bb;
                    let remaining = if action == Fold { 0. } else { net + spent };
                    let se = if full {
                        String::new()
                    } else {
                        price.error.map_or_else(
                            || "  SE unavailable".into(),
                            |x| format!("  SE {:.4}", x / bb),
                        )
                    };
                    println!(
                        "  hand {frequency:.4}%  net {net:+.4}  from here {remaining:+.4}{se}"
                    );
                } else {
                    println!("  no measured price for this hand");
                }
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "joint"
    {
        return joint::run(rest);
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "compare"
    {
        return compare::run(rest);
    }
    if let [cmd, rest @ ..] = args.as_slice()
        && cmd == "practice"
    {
        return practice::run(rest);
    }
    let (mut study, rest) = match args.as_slice() {
        [cmd] if cmd == "copy" => {
            print!("{}", example()?.to_json()?);
            return Ok(());
        }
        [cmd, key] if cmd == "copy" && key == "duel" => {
            print!("{}", duel()?.to_json()?);
            return Ok(());
        }
        [cmd, rest @ ..] if cmd == "duel" => (duel()?, rest),
        [cmd, rest @ ..] if cmd == "demo" => (example()?, rest),
        [cmd, path, rest @ ..] if cmd == "open" => (read(path)?, rest),
        _ => return Err(USAGE.into()),
    };
    match rest {
        [] => {}
        [s] => {
            let n = s.parse::<usize>().map_err(|_| USAGE)?;
            if !(1..=16).contains(&n) {
                return Err("Choose 1 to 16 workers.".into());
            }
            study.preflop.schedule.opening.threads = n;
            for round in &mut study.rounds {
                round.config.threads = n;
            }
        }
        _ => return Err(USAGE.into()),
    }
    replay(&study)
}
