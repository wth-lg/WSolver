//! Compare full-width rules on the same frozen six-handed line.
//! Run `cargo run --locked --release --example two_streets -- compare 8 100 4s Kd`.
//! Substitute `checkdown` for `compare` to forbid betting on the river.
//! Run `hand 8 100 4s` to follow Kc Qd. Use `cached` for fast checkdowns.
#[path = "two_streets/read.rs"]
mod read;
use chop_solver::{
    cards::{parse_board, parse_card},
    equity::combo_index,
};
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::{
    env,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};
use wsolver::{
    postflop::update::METHODS,
    table::{
        Action::{Call, Check, RaiseTo},
        sampled::six::{EXAMPLE, Opening, Rule, Sampling, Situation, ThreeBet, flop::Study},
        streets::{Level, Size, Sizes},
        turn::{Options, Plan},
    },
};

static STOP: AtomicBool = AtomicBool::new(false);
const LIMIT: usize = 1024 * 1024 * 1024;

fn flop(threads: usize) -> Result<Study, String> {
    let setup = ThreeBet::default();
    let mut line = setup.line(Situation::Caller);
    line.push((3, Call));
    let mut o = EXAMPLE;
    o.threads = threads;
    let start = Opening::new(&setup.game())?
        .train(o, &STOP)?
        .ok_or("Stopped.")?;
    let board = parse_board("Qs 8h 3c")?.try_into().unwrap();
    let f = start.flop(&line, board)?;
    let plan = Arc::new(f.plan(&[f.bet_percent(50)?], &[])?);
    let mut fit = plan.options();
    fit.threads = threads;
    fit.seed = 42;
    plan.train(fit, Rule::Linear, Sampling::Balanced, &STOP)?
        .ok_or("Stopped.".into())
}

fn joint(f: &Study, turn: &str, river: bool, pool: &ThreadPool) -> Result<Arc<Plan>, String> {
    let action = [(5, Check), (3, RaiseTo(23)), (5, Call)];
    let position = f.advance(&action, parse_card(turn)?)?;
    let half = Level {
        common: vec![Size::Pot(5000)],
        ..Default::default()
    };
    let sizes = Sizes {
        turn: vec![half.clone()],
        river: if river { vec![half] } else { vec![] },
        ..Default::default()
    };
    Ok(Arc::new(
        Plan::from_line(&position, &sizes, LIMIT, pool, &STOP)?.ok_or("Stopped.")?,
    ))
}

fn measure(
    p: &Arc<Plan>,
    mode: &str,
    turn: &str,
    rounds: u32,
    pool: &ThreadPool,
    index: usize,
) -> Result<(), String> {
    let chips = p.chips();
    let bb = f64::from(chips.blind);
    let q = p.runouts().chance();
    let fallback = q.fallback().iter().copied().sum::<u16>();
    let rows = q.hands()[0];
    let pair = combo_index(parse_card("Kc")?, parse_card("Qd")?) as u16;
    let bytes = p.training_bytes();
    for j in 0..METHODS.len() {
        let (method, _, key) = METHODS[(j + index) % METHODS.len()];
        let opts = Options {
            method,
            rounds,
            check_every: (rounds / 5).max(1),
            target: None,
            bytes: LIMIT,
        };
        let start = Instant::now();
        let mut samples = Vec::new();
        let result = p
            .train(opts, pool, &STOP, |u| {
                if let Some(g) = u.gap {
                    samples.push((u.round, g, start.elapsed().as_secs_f64() * 1000.))
                }
            })?
            .ok_or("Stopped.")?;
        let policy = result.strategy();
        let bet = |id| p.cell(0, None, id, 1).map(|i| 100. * policy[i]);
        let all = rows
            .iter()
            .map(|h| h.probability * bet(h.combo).unwrap())
            .sum::<f64>();
        let named = bet(pair).map(|x| format!("{x:.7}")).unwrap_or_default();
        let seat = |s: usize| (result.evaluation().seats[s].played - f64::from(chips.paid[s])) / bb;
        for (k, g, ms) in samples {
            print!(
                "{mode},{turn},{},{key},{k},{:.9},{:.9},{ms:.3},{bytes},{fallback},",
                pool.current_num_threads(),
                g / bb,
                100. * g / f64::from(chips.pot)
            );
            if k == rounds {
                println!("{:.8},{:.8},{all:.7},{named}", seat(0), seat(1));
            } else {
                println!(",,,");
            }
        }
    }
    Ok(())
}

const USAGE: &str = "Choose hand, compare, checkdown or cached, 1–16 workers, 1–10000 rounds and optional turn cards.";
fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or("compare".into());
    let betting = match mode.as_str() {
        "compare" | "hand" => true,
        "checkdown" | "cached" => false,
        _ => return Err(USAGE.into()),
    };
    let threads = args
        .next()
        .unwrap_or("8".into())
        .parse()
        .map_err(|_| USAGE)?;
    let rounds = args
        .next()
        .unwrap_or("100".into())
        .parse()
        .map_err(|_| USAGE)?;
    if !(1..=16).contains(&threads) || !(1..=10000).contains(&rounds) {
        return Err(USAGE.into());
    }
    let mut turns: Vec<_> = args.collect();
    if turns.is_empty() {
        turns.push("4s".to_owned());
    }
    for c in &turns {
        parse_card(c)?;
    }
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let f = flop(threads)?;
    if mode == "hand" {
        for c in turns {
            read::lesson(&joint(&f, &c, true, &pool)?, &c, rounds, &pool)?;
        }
        return Ok(());
    }
    println!(
        "mode,turn,threads,method,round,gap_bb,gap_pot_pct,elapsed_ms,bytes,fallback_hands,final_bb_net,final_btn_net,final_bet_pct,final_kcqd_bet_pct"
    );
    for (i, c) in turns.iter().enumerate() {
        let p = joint(&f, c, betting, &pool)?;
        let p = if mode == "cached" {
            read::checked(&p, &pool)?
        } else {
            p
        };
        measure(&p, &mode, c, rounds, &pool, i)?;
    }
    Ok(())
}
