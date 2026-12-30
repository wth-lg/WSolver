//! Run without arguments for a quick comparison. Use "caller" for the
//! first limp, "study" for both proposals, or "lines" for nine paths.
//! Optional arguments after the mode are worker count and seed count.
use std::{
    env,
    sync::{Arc, atomic::AtomicBool},
};
use wsolver::table::{
    Action::{self, *},
    Game, Menu,
    sampled::{
        Options, evaluate,
        six::{
            Challenge, Continuation, EXAMPLE, Opening, Profile,
            Rule::{self, *},
            TrainingDraws::{self, *},
        },
    },
};

const SEATS: [&str; 6] = ["UTG", "HJ", "CO", "BTN", "SB", "BB"];
const RULES: [Rule; 6] = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];
const RAISE: Action = RaiseTo(5);
static STOP: AtomicBool = AtomicBool::new(false);

fn opening(seed: u64, rule: Rule, threads: usize) -> Result<Arc<Profile>, String> {
    let game = Game {
        stacks: vec![200; 6],
        button: 3,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: vec![Menu {
            to: vec![5],
            all_in: false,
        }],
    };
    let profile = Opening::new(&game)?
        .train_rule(
            Options {
                seed,
                threads,
                ..EXAMPLE
            },
            rule,
            &STOP,
        )?
        .ok_or("Training stopped.")?;
    Ok(Arc::new(profile))
}

fn node(p: &Profile, path: &[Action]) -> Result<usize, String> {
    let mut n = p.tree().root();
    for &a in path {
        n = n.play(n.actor().ok_or("No more moves.")?, a)?;
    }
    Ok(n.index())
}

fn lesson(caller: bool, threads: usize) -> Result<(), String> {
    let (rule, calls) = if caller {
        (DiscountPlus, 1)
    } else {
        (Linear, 5)
    };
    let p = opening(EXAMPLE.seed, rule, threads)?;
    let n = node(&p, &[Call; 5][..calls])?;
    let c = p.compare_from(n, &STOP)?.ok_or("Comparison stopped.")?;
    let s = c.test(&STOP)?.ok_or("Test stopped.")?;
    println!(
        "Six players at 100 bb, calls so far {calls}, one 2.5 bb raise size. Checkdown, no rake."
    );
    println!(
        "Seed {}, {rule:?}, opening {:?}, extra {:?}, prices {:?}.",
        s.seed,
        p.proposals(),
        c.continuation.proposals(),
        c.original.interval.proposals
    );
    let hand = 27;
    let actor = c.original.actor;
    println!(
        "KQo for {}. Support counts deals with positive opponent reach.",
        SEATS[actor]
    );
    for (title, chart) in [("Original", &c.original), ("New", &c.retrained)] {
        let row = &chart.classes[hand];
        let values = row.conditional.as_ref().ok_or("No estimate.")?;
        let a = chart
            .actions
            .iter()
            .position(|&x| x == RAISE)
            .ok_or("No raise.")?;
        let b = chart
            .actions
            .iter()
            .position(|&x| matches!(x, Check | Call))
            .ok_or("No passive action.")?;
        let gap = values.difference(a, b).unwrap();
        let rate = values.mix.as_ref().ok_or("Missing support.")?[a] * 100.;
        println!(
            "{title}   {} supporting deals   Raise {rate:.3}%   Raise minus {:?} {:+.4} bb   SE {:.4} bb",
            row.training.counterfactual,
            chart.actions[b],
            gap.ticks / 2.,
            gap.standard_error.ok_or("No error estimate.")? / 2.
        );
    }
    println!(
        "Alternative plans for all hands. Fit {:?}. Score {:?}.",
        s.fit.proposals, s.test.proposals
    );
    println!("Gains in bb against the corresponding opponents, one player changing at a time.");
    println!("Seat  Original      New    Change   Paired SE");
    for (seat, g) in SEATS.into_iter().zip(s.seats) {
        println!(
            "{seat:<5} {:+8.5} {:+9.5} {:+9.5} {:10.5}",
            g.original.ticks / 2.,
            g.retrained.ticks / 2.,
            g.difference.ticks / 2.,
            g.difference.standard_error.ok_or("No paired error.")? / 2.
        );
    }
    println!("Errors cover fresh deals only. A local change cannot certify equilibrium.");
    Ok(())
}

fn write(spot: &str, c: &Continuation, s: &Challenge) {
    let p = c.original();
    let run = c.proposals();
    for (i, g) in s.seats.iter().enumerate() {
        let decisions: Vec<_> = c.decisions().iter().filter(|d| d.actor == i).collect();
        let rows = decisions.len() * 169;
        let mut min = u32::MAX;
        let mut sparse = 0usize;
        let mut empty = 0usize;
        for d in decisions {
            for h in &d.classes {
                min = min.min(h.coverage.dealt);
                sparse += usize::from(h.coverage.counterfactual < 100);
                empty += usize::from(h.coverage.counterfactual == 0);
            }
        }
        print!(
            "{},{:?},{spot},{:?},{},{},{},{},{},{},{},{},{},{},{:.3},{rows},",
            s.seed,
            p.rule(),
            c.draws(),
            SEATS[i],
            run.start,
            run.end,
            c.accepted(),
            s.fit.proposals.start,
            s.fit.proposals.end,
            s.fit.accepted,
            s.test.proposals.start,
            s.test.proposals.end,
            s.test.accepted,
            s.effective_samples
        );
        if rows == 0 {
            println!(",,,,,,,,,,");
            continue;
        }
        print!("{min},{sparse},{empty},{},{}", g.fitted[0], g.fitted[1]);
        for x in [g.original, g.retrained, g.difference] {
            print!(",{:.9},", x.ticks / 2.);
            if let Some(se) = x.standard_error {
                print!("{:.9}", se / 2.);
            }
        }
        println!();
    }
}

fn study(p: &Arc<Profile>, draws: TrainingDraws) -> Result<(), String> {
    let opts = Options {
        start: 2_200_000,
        batches: 60,
        batch_size: 32_768,
        ..p.options()
    };
    let n = node(p, &[Call; 5])?;
    let c = p
        .train_from(n, opts, draws, &STOP)?
        .ok_or("Training stopped.")?;
    let test = evaluate::Options {
        fit: 1_572_864,
        test: 786_432,
        threads: opts.threads,
        max_memory_mb: 128,
    };
    let score = c
        .challenge(50_000_000 - c.proposals().end, test, &STOP)?
        .ok_or("Scoring stopped.")?;
    write("bb", &c, &score);
    Ok(())
}

fn lines(p: &Arc<Profile>) -> Result<(), String> {
    let paths: [(&str, &[Action]); 9] = [
        ("first", &[Call]),
        ("two", &[Call; 2]),
        ("bb", &[Call; 5]),
        ("raise", &[Call, Call, Call, Call, Call, RAISE]),
        ("paid", &[Call, Call, Call, Call, Call, RAISE, Call]),
        ("early", &[RAISE]),
        (
            "late",
            &[Call, Call, Call, Call, Call, RAISE, Call, Fold, Fold, Call],
        ),
        ("dead", &[Fold, RAISE, Fold, Call]),
        ("tight", &[Fold; 4]),
    ];
    for (name, path) in paths {
        let c = p
            .compare_from(node(p, path)?, &STOP)?
            .ok_or("Training stopped.")?;
        let score = c.test(&STOP)?.ok_or("Scoring stopped.")?;
        write(name, &c.continuation, &score);
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "lesson".into());
    let threads = match args.next() {
        Some(v) => v.parse().map_err(|_| "Choose 1 to 16 workers.")?,
        None => EXAMPLE.threads,
    };
    let count = match mode.as_str() {
        "lesson" | "caller" => 1,
        "study" => 17,
        "lines" => 9,
        _ => return Err("Use lesson, caller, study or lines.".into()),
    };
    let take = match args.next() {
        None => count,
        Some(s) => s.parse().map_err(|_| "Use a positive seed count.")?,
    };
    if !(1..=count).contains(&take) || !(1..=16).contains(&threads) || args.next().is_some() {
        return Err(format!(
            "Use {mode}, 1 to 16 workers and 1 to {count} seeds."
        ));
    }
    if count == 1 {
        return lesson(mode == "caller", threads);
    }
    println!(
        "seed,rule,spot,draws,seat,train_start,train_end,train_accepted,fit_start,fit_end,fit_accepted,test_start,test_end,test_accepted,effective,rows,min_dealt,under_100,no_support,fit_original,fit_new,original_bb,original_se,new_bb,new_se,change_bb,change_se"
    );
    let first = if mode == "study" { 16500 } else { 17300 };
    for seed in std::iter::once(EXAMPLE.seed).chain(first..).take(take) {
        for rule in RULES {
            if mode == "lines" && seed != EXAMPLE.seed && !matches!(rule, Linear | Discount) {
                continue;
            }
            let p = opening(seed, rule, threads)?;
            if mode == "lines" {
                lines(&p)?;
            } else {
                study(&p, Mixed)?;
                study(&p, Focused)?;
            }
        }
    }
    Ok(())
}
