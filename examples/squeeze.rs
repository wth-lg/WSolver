//! Print the big blind's decision and both replies with "hand 8 2.5 10".
//! Use "study 8 4" to estimate six local methods over four fresh seeds.
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::table::sampled::{
    Options,
    six::{
        Chart, Opening, Profile,
        Rule::{self, *},
        Situation::{self, *},
        ThreeBet, raise_to_ticks,
    },
};

static STOP: AtomicBool = AtomicBool::new(false);

fn train(game: ThreeBet, threads: usize, seed: u64, rule: Rule) -> Result<Profile, String> {
    let opts = Options {
        threads,
        seed,
        ..game.options()
    };
    Opening::new(&game.game())?
        .train_rule(opts, rule, &STOP)?
        .ok_or("Training stopped.".into())
}

fn bb(ticks: u32) -> f64 {
    f64::from(ticks) * 0.5
}

fn prices(c: &Chart, a: usize, b: usize) -> Result<(), String> {
    for (name, row) in [
        ("KQo", &c.classes[27]),
        ("AA", &c.classes[0]),
        ("Range", &c.total),
    ] {
        let Some(v) = &row.conditional else {
            println!("{name}   No price on this line.");
            continue;
        };
        let diff = v.difference(a, b).ok_or("Missing comparison.")?;
        let error = diff
            .standard_error
            .map_or_else(|| "unknown".into(), |s| format!("{:.4}", s / 2.));
        let net = v
            .values
            .iter()
            .map(|x| format!("{:+.4}", x.ticks / 2.))
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "{name}   net {net}   difference {:+.4}   SE {error}   {} training   {:.1} effective",
            diff.ticks / 2.,
            row.training.counterfactual,
            v.effective_samples
        );
    }
    Ok(())
}

fn hand(threads: usize, open: u32, over: u32) -> Result<(), String> {
    let game = ThreeBet::new(&[open], &[over])?;
    let p = train(game, threads, 42, Linear)?;
    let (o, r) = (bb(open), bb(over));
    println!("Six seats, 100 bb. Linear CFR, seed 42. No limps, 4-bets, postflop betting or rake.");
    println!("UTG and HJ fold. Cutoff opens to {o} bb. Button calls, small blind folds.");
    println!(
        "Net bb include earlier contributions. Range forces each move with every reaching hand."
    );
    for (spot, name) in [
        (Squeeze, "Big blind"),
        (FaceSqueeze, "Cutoff after the squeeze"),
        (Caller, "Button after the cutoff folds"),
    ] {
        let n = p.tree().replay(&game.line(spot))?;
        let c = p.study_chart(n.index(), &STOP)?.ok_or("Pricing stopped.")?;
        let pot = bb(n.bets().iter().sum());
        let paid = bb(n.bets()[c.actor]);
        println!(
            "\n{name}   {pot} bb pot   {paid} bb paid   {} accepted",
            c.interval.accepted
        );
        if spot == Squeeze {
            println!(
                "Fold, call {} more or squeeze to {r} for {} more. Squeeze minus call.",
                o - paid,
                r - paid
            );
            prices(&c, 2, 1)?;
        } else {
            println!("Fold or call {} more. Call minus fold.", r - paid);
            prices(&c, 1, 0)?;
        }
    }
    println!("SE covers paired pricing noise only. Sparse training can change the answer.");
    Ok(())
}

fn study(threads: usize, seeds: u64) -> Result<(), String> {
    if !(1..=4).contains(&seeds) {
        return Err("Choose 1–4 seeds.".into());
    }
    let single = ThreeBet::default();
    let wide = ThreeBet::new(&[5, 10], &[18, 24])?;
    eprintln!(
        "Signed gains in bb per deal on the held-out test deals. SE covers scoring only. No rake or later betting."
    );
    print!(
        "sizes,seed,rule,train_ms,fit_and_test_ms,train,fit,test,bb_min,co_min,btn_min,missing_fit"
    );
    for seat in ["utg", "hj", "co", "btn", "sb", "bb"] {
        print!(",{seat},{seat}_se");
    }
    println!();
    let rules = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];
    for i in 0..seeds {
        for (name, game) in [("single", single), ("two_each", wide)] {
            for j in 0..rules.len() {
                let rule = rules[(j + i as usize) % rules.len()];
                let seed = 19450 + i;
                let start = Instant::now();
                let p = train(game, threads, seed, rule)?;
                let ms = start.elapsed().as_secs_f64() * 1000.;
                let start = Instant::now();
                let check = p
                    .evaluate(p.response_options(), &STOP)?
                    .ok_or("Evaluation stopped.")?;
                let test_ms = start.elapsed().as_secs_f64() * 1000.;
                let min = |spot: Situation| -> Result<u32, String> {
                    let n = p.tree().replay(&game.line(spot))?;
                    let d = p.decision(n.index()).ok_or("Missing decision.")?;
                    Ok(d.classes
                        .iter()
                        .map(|h| h.coverage.counterfactual)
                        .min()
                        .unwrap_or(0))
                };
                let missing = check
                    .responses
                    .iter()
                    .flat_map(|d| &d.classes)
                    .filter(|h| h.action.is_none())
                    .count();
                print!(
                    "{name},{seed},{rule:?},{ms:.2},{test_ms:.2},{},{},{},{},{},{},{missing}",
                    p.proposals().end - p.proposals().start,
                    check.fit.accepted,
                    check.test.accepted,
                    min(Squeeze)?,
                    min(FaceSqueeze)?,
                    min(Caller)?
                );
                for seat in &check.seats {
                    let err = seat
                        .change
                        .standard_error
                        .ok_or("Missing test precision.")?;
                    print!(",{:.9},{:.9}", seat.change.ticks / 2., err / 2.);
                }
                println!();
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let workers = args.get(1).map_or(Ok(8), |s| s.parse()).unwrap_or(0);
    if !(1..=16).contains(&workers) {
        return Err("Choose 1–16 workers.".into());
    }
    match args.first().map_or("hand", String::as_str) {
        "hand" if args.len() <= 2 => hand(workers, 5, 20),
        "hand" if args.len() == 4 => hand(
            workers,
            raise_to_ticks(&args[2])?,
            raise_to_ticks(&args[3])?,
        ),
        "study" if args.len() <= 3 => study(
            workers,
            args.get(2).map_or(Ok(4), |s| s.parse()).unwrap_or(0),
        ),
        _ => Err("Use hand [workers [open_bb reraise_bb]] or study [workers [seeds]].".into()),
    }
}
