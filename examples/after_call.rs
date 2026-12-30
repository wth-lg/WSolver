//! Carry a six-seat line onto Qs 8h 3c. Run without arguments for a squeeze,
//! with "call" or "limps" for a different table, or "study 8 4" for CSV.
//! Use "journey 8 1" to play deal 1 or "later 8 4" for later-street CSV.
//! Use "reach 8 4" to compare conditional prices over four fresh draws.
//! Use "drill 8" or "cutoff 8" for five questions. Add 12122 to replay five moves.
#[path = "after_call/drill.rs"]
mod drill;
#[path = "after_call/reach.rs"]
mod reach;
#[path = "after_call/streets.rs"]
mod streets;
use chop_solver::{
    cards::{parse_board, parse_card},
    equity::combo_index,
};
use std::{
    env,
    sync::{Arc, atomic::AtomicBool},
    time::Instant,
};
use wsolver::table::{
    Action::{self, *},
    Game,
    sampled::six::{
        EXAMPLE, Opening,
        Rule::{self, *},
        Sampling, Situation, ThreeBet,
        flop::{Plan, Study},
    },
};

static STOP: AtomicBool = AtomicBool::new(false);
const RULES: [Rule; 6] = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];
const SEATS: [&str; 6] = ["UTG", "HJ", "CO", "BTN", "SB", "BB"];

fn prepare(mode: &str, threads: usize) -> Result<Arc<Plan>, String> {
    let setup = ThreeBet::default();
    let mut game = setup.game();
    let line = match mode {
        "squeeze" | "call" => {
            // The cutoff opens, the button calls and the small blind folds.
            let heads_up = mode == "squeeze";
            let mut line = setup.line(if heads_up {
                Situation::Caller
            } else {
                Situation::Squeeze
            });
            line.push((if heads_up { 3 } else { 5 }, Call));
            line
        }
        "limps" => {
            game.raises.truncate(1);
            game.allow_limps = true;
            (0..5).map(|s| (s, Call)).chain([(5, Check)]).collect()
        }
        _ => {
            return Err(
                "Choose squeeze, call, limps, study, journey, later, reach, drill or cutoff."
                    .into(),
            );
        }
    };
    build(&game, &line, threads)
}
fn build(game: &Game, line: &[(usize, Action)], threads: usize) -> Result<Arc<Plan>, String> {
    let mut o = EXAMPLE;
    o.threads = threads;
    let p = Opening::new(game)?.train(o, &STOP)?.ok_or("Stopped.")?;
    let flop = parse_board("Qs 8h 3c")?.try_into().unwrap();
    let f = p.flop(line, flop)?;
    Ok(Arc::new(f.plan(&[f.bet_percent(50)?], &[])?))
}
fn run(plan: &Arc<Plan>, threads: usize, rule: Rule, seed: u64) -> Result<Study, String> {
    let mut o = plan.options();
    o.threads = threads;
    o.seed = seed;
    Arc::clone(plan)
        .train(o, rule, Sampling::Balanced, &STOP)?
        .ok_or("Stopped.".into())
}
fn hand() -> Result<u16, String> {
    Ok(combo_index(parse_card("Kc")?, parse_card("Qd")?) as u16)
}
fn show(mode: &str, threads: usize) -> Result<(), String> {
    let plan = prepare(mode, threads)?;
    let f = plan.start();
    let x = run(&plan, threads, Linear, 42)?;
    let hero = f.first();
    let id = hand()?;
    let row = x.hand(0, id).ok_or("No starting hand.")?;
    println!(
        "{mode} on Qs 8h 3c. Six earlier ranges, fixed preflop actions. No rake or flop raises. The turn and river check through."
    );
    println!(
        "Pot {} bb, {} first. Bet {} bb or check.",
        f.pot() as f64 / 2.,
        SEATS[hero],
        f.bet_percent(50)? as f64 / 2.
    );
    println!(
        "Kc Qd   Bet {:.2}%   {} supporting training deals",
        row.strategy()[1] * 100.,
        row.coverage.counterfactual
    );
    println!("Net results include earlier payments. SE describes paired pricing noise only.");
    for (i, r) in x
        .price_twice(0, id, &STOP)?
        .ok_or("Stopped.")?
        .iter()
        .enumerate()
    {
        let v = r.total.conditional.as_ref().ok_or("No price.")?;
        let delta = v.difference(1, 0).unwrap();
        println!(
            "Sample {}   Check {:+.4}   Bet {:+.4}   Bet minus check {:+.4}   SE {:.4}   {:.0} effective   {:.3}% supported",
            i + 1,
            v.values[0].ticks / 2.,
            v.values[1].ticks / 2.,
            delta.ticks / 2.,
            delta.standard_error.ok_or("Too few price observations.")? / 2.,
            v.effective_samples,
            v.supported_share * 100.
        );
    }
    let test = x.test_replies(&STOP)?.ok_or("Stopped.")?;
    println!(
        "Fitted replies on {} fresh deals. {} earlier or original-policy fallback deals.",
        test.test.accepted, test.fallback
    );
    for (s, r) in SEATS.iter().zip(&test.seats) {
        println!(
            "{s:>3}   Net {:+.4}   Gain {:+.4}   SE {:.4}   {} deals could need the original move",
            r.original.ticks / 2.,
            r.gain.ticks / 2.,
            r.gain.standard_error.ok_or("Too few test deals.")? / 2.,
            r.kept
        );
    }
    Ok(())
}

fn columns() {
    print!(
        "pot,seed,method,train_ms,reply_ms,proposals,accepted,train_fallback,fit,test,test_effective,test_fallback,kq_count,kq_bet"
    );
    for s in SEATS {
        print!(",{s},{s}_se,{s}_kept");
    }
    println!();
}

fn measure(
    mode: &str,
    plan: &Arc<Plan>,
    threads: usize,
    seed: u64,
    rule: Rule,
) -> Result<(), String> {
    let o = plan.options();
    let now = Instant::now();
    let x = run(plan, threads, rule, seed)?;
    let train = now.elapsed().as_secs_f64() * 1000.;
    let now = Instant::now();
    let y = x.test_replies(&STOP)?.ok_or("Stopped.")?;
    let elapsed = now.elapsed().as_secs_f64() * 1000.;
    let h = x.hand(0, hand()?).ok_or("No starting hand.")?;
    print!(
        "{mode},{seed},{rule:?},{train:.2},{elapsed:.2},{},{},{},{},{},{:.2},{},{},{:.9}",
        o.batches as usize * o.batch_size,
        x.accepted(),
        x.fallback(),
        y.fit.accepted,
        y.test.accepted,
        y.effective_samples,
        y.fallback,
        h.coverage.counterfactual,
        h.strategy()[1]
    );
    for seat in y.seats {
        print!(
            ",{:.9},{:.9},{}",
            seat.gain.ticks / 2.,
            seat.gain.standard_error.ok_or("Too few test deals.")? / 2.,
            seat.kept
        );
    }
    println!();

    Ok(())
}

fn study(threads: usize, seeds: u64) -> Result<(), String> {
    columns();
    for mode in ["squeeze", "call", "limps"] {
        let plan = prepare(mode, threads)?;
        for seed in 28190..28190 + seeds {
            for rule in RULES {
                measure(mode, &plan, threads, seed, rule)?;
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or("squeeze".into());
    let threads = args
        .next()
        .unwrap_or("8".into())
        .parse()
        .ok()
        .filter(|n| (1..=16).contains(n))
        .ok_or("Choose 1 to 16 workers.")?;
    if matches!(mode.as_str(), "drill" | "cutoff") {
        let moves = args.next();
        if args.next().is_some() {
            return Err(format!("Use {mode} [workers] [five moves]."));
        }
        return drill::play(threads, mode == "cutoff", moves.as_deref());
    }
    if mode == "journey" {
        let i = args
            .next()
            .unwrap_or("1".into())
            .parse()
            .ok()
            .filter(|&i| i > 0)
            .ok_or("Choose a positive deal number.")?;
        if args.next().is_some() {
            return Err("Use journey [workers] [deal].".into());
        }
        return streets::journey(threads, i);
    }
    if mode == "reach" {
        let repeats = args
            .next()
            .unwrap_or("4".into())
            .parse()
            .ok()
            .filter(|n| (1..=8).contains(n))
            .ok_or("Choose 1 to 8 samples.")?;
        if args.next().is_some() {
            return Err("Use reach [workers] [samples].".into());
        }
        return reach::study(threads, repeats);
    }
    if matches!(mode.as_str(), "study" | "later") {
        let n = args
            .next()
            .unwrap_or("4".into())
            .parse()
            .ok()
            .filter(|n| (1..=8).contains(n))
            .ok_or("Choose 1 to 8 seeds.")?;
        if args.next().is_some() {
            return Err(format!("Use {mode} [workers] [seeds]."));
        }
        if mode == "later" {
            return streets::study(threads, n);
        }
        eprintln!(
            "Frozen preflop, seed 42. Only the flop seed and method vary. Gains and paired test errors in bb, kept counts in deals."
        );
        study(threads, n)
    } else if args.next().is_some() {
        Err("Use squeeze, call or limps followed by an optional worker count.".into())
    } else {
        show(&mode, threads)
    }
}
