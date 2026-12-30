//! Run without arguments for the big blind after five callers.
//! Use "hand 8 2.5 5" for eight workers and a choice of opening totals.
//! Use "study 8 4" to reproduce every row of the schedule comparison.
use std::{
    env,
    sync::{Arc, atomic::AtomicBool},
};
use wsolver::table::{
    Action::{self, Call, RaiseTo},
    Game, Menu,
    sampled::{
        Options,
        six::{
            Chart, Opening, Profile,
            Rule::{self, *},
            TWO_SIZES,
        },
    },
};

static STOP: AtomicBool = AtomicBool::new(false);
const CALLS: [(usize, Action); 5] = [(0, Call), (1, Call), (2, Call), (3, Call), (4, Call)];

fn train(sizes: [u32; 2], o: Options, rule: Rule) -> Result<Profile, String> {
    Opening::new(&Game {
        stacks: vec![200; 6],
        button: 3,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: vec![Menu {
            to: sizes.to_vec(),
            all_in: false,
        }],
    })?
    .train_rule(o, rule, &STOP)?
    .ok_or("Training stopped.".into())
}

fn bb(n: u32) -> f64 {
    f64::from(n) * 0.5
}

fn values(label: &str, c: &Chart, a: usize, b: usize) -> Result<(), String> {
    println!("{label}   {} accepted deals", c.interval.accepted);
    for (name, row) in [
        ("KQo", &c.classes[27]),
        ("76s", &c.classes[99]),
        ("Range", &c.total),
    ] {
        let seen = row.training.counterfactual;
        let Some(v) = &row.conditional else {
            println!("{name} no estimate");
            continue;
        };
        let gap = v
            .difference(a, b)
            .ok_or("Expected a pair of action prices.")?;
        let se = gap
            .standard_error
            .map_or_else(|| "unknown".to_owned(), |s| format!("{:.4}", s / 2.));
        let net = v
            .values
            .iter()
            .map(|x| format!("{:+.4}", x.ticks / 2.))
            .collect::<Vec<_>>()
            .join(" ");
        let mix = v.mix.as_ref().map_or_else(
            || "unavailable".to_owned(),
            |m| {
                m.iter()
                    .map(|p| format!("{:.2}%", 100. * p))
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        );
        println!(
            "{name}   use {mix}   net {net}   gap {:+.4}   SE {se}   {seen} supporting   {:.1} effective",
            gap.ticks / 2.,
            v.effective_samples
        );
    }
    Ok(())
}

fn hand(threads: usize, sizes: [u32; 2]) -> Result<(), String> {
    let p = Arc::new(train(
        sizes,
        Options {
            threads,
            ..TWO_SIZES
        },
        Linear,
    )?);
    let [small, large] = sizes.map(bb);
    println!("Six players with 100 bb each. Linear CFR, seed 42, no rake or postflop bets.");
    println!(
        "Rates and net prices follow the move order below. A range price forces that move with every hand."
    );
    println!(
        "Five callers. Check, raise to {small} or raise to {large} bb. Gap is larger minus smaller in bb."
    );
    let n = p.tree().replay(&CALLS)?;
    let c = p.study_chart(n.index(), &STOP)?.ok_or("Pricing stopped.")?;
    values("Big blind", &c, 2, 1)?;
    let both = p
        .compare_from(n.index(), &STOP)?
        .ok_or("Comparison stopped.")?;
    values("Original on shared draws", &both.original, 2, 1)?;
    values("Extra training on shared draws", &both.retrained, 2, 1)?;
    for size in sizes {
        let reply = n.play(5, RaiseTo(size))?;
        let q = p
            .study_chart(reply.index(), &STOP)?
            .ok_or("Pricing stopped.")?;
        let size = bb(size);
        println!(
            "Facing {size} bb. Fold or call {} bb more. Gap is call minus fold.",
            size - 1.
        );
        values("First caller", &q, 1, 0)?;
    }
    println!(
        "SE measures noise in the paired gap only. Sparse training and rare hands limit estimates."
    );
    Ok(())
}
fn study(threads: usize, seeds: u64) -> Result<(), String> {
    if !(1..=4).contains(&seeds) {
        return Err("Choose 1–4 seeds.".into());
    }
    let plans = [
        (TWO_SIZES.batches, TWO_SIZES.batch_size),
        (20, 16_384),
        (40, 7_168),
        (120, 1_280),
    ];
    let end = u64::from(TWO_SIZES.batches) * TWO_SIZES.batch_size as u64;
    eprintln!(
        "Six players at 100 bb each. No rake or later betting. Fit 262144 then test 65536. Signed gains in bb per deal. Largest and mean count losses as zero."
    );
    println!(
        "small_bb,large_bb,seed,rule,batches,batch_size,attempts,largest,mean,missing,under100,bb_min,bb_under100,first_caller_min,first_caller_under100,fit_missing,utg,hj,co,btn,sb,bb"
    );
    for seed in 19_400..19_400 + seeds {
        for sizes in [[5, 10], [4, 5]] {
            for rule in [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus] {
                for i in 0..plans.len() {
                    let (batches, batch_size) = plans[(i + seed as usize) % plans.len()];
                    let attempts = u64::from(batches) * batch_size as u64;
                    // Different affordable training lengths, same fit and score cards.
                    let o = Options {
                        seed,
                        start: end - attempts,
                        batches,
                        batch_size,
                        threads,
                        ..TWO_SIZES
                    };
                    let p = train(sizes, o, rule)?;
                    row(&p, sizes, attempts)?;
                }
            }
        }
    }
    Ok(())
}

fn row(p: &Profile, sizes: [u32; 2], attempts: u64) -> Result<(), String> {
    let r = p
        .evaluate(p.response_options(), &STOP)?
        .ok_or("Evaluation stopped.")?;
    let gains = r.seats.each_ref().map(|a| a.change.ticks * 0.5);
    let largest = gains.into_iter().fold(0., f64::max);
    let mean = gains.into_iter().map(|x| x.max(0.)).sum::<f64>() / 6.;
    let counts = || {
        p.decisions()
            .iter()
            .flat_map(|d| d.classes.iter().map(|h| h.coverage.counterfactual))
    };
    let missing = counts().filter(|&h| h == 0).count();
    let weak = counts().filter(|&h| h < 100).count();
    let skipped = r
        .responses
        .iter()
        .flat_map(|d| &d.classes)
        .filter(|h| h.action.is_none())
        .count();
    let blind = p.tree().replay(&CALLS)?;
    let caller = blind.play(5, RaiseTo(sizes[1]))?;
    let o = p.options();
    print!(
        "{},{},{},{:?},{},{},{attempts},{largest:.9},{mean:.9},{missing},{weak}",
        bb(sizes[0]),
        bb(sizes[1]),
        o.seed,
        p.rule(),
        o.batches,
        o.batch_size
    );
    for n in [blind, caller] {
        let d = p.decision(n.index()).ok_or("Expected a decision.")?;
        let counts = || d.classes.iter().map(|x| x.coverage.counterfactual);
        print!(
            ",{},{}",
            counts().min().unwrap_or(0),
            counts().filter(|&x| x < 100).count()
        );
    }
    println!(",{skipped},{}", gains.map(|x| format!("{x:.9}")).join(","));
    Ok(())
}

fn size(s: &str) -> Result<u32, String> {
    let error = "Choose a raise to 2–100 bb in half-blind steps.";
    let (whole, part) = s.trim().split_once('.').unwrap_or((s.trim(), ""));
    let half = match part.trim_end_matches('0') {
        "" => 0,
        "5" => 1,
        _ => return Err(error.into()),
    };
    let whole = whole
        .parse::<u32>()
        .ok()
        .filter(|x| (2..=100).contains(x))
        .ok_or(error)?;
    if whole == 100 && half != 0 {
        return Err(error.into());
    }
    Ok(whole * 2 + half)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let threads = args.get(1).map_or(Ok(8), |s| s.parse()).unwrap_or(0);
    if !(1..=16).contains(&threads) {
        return Err("Choose 1–16 workers.".into());
    }
    match args.first().map_or("hand", String::as_str) {
        "hand" if args.len() <= 2 => hand(threads, [5, 10]),
        "hand" if args.len() == 4 => {
            let sizes = [size(&args[2])?, size(&args[3])?];
            if sizes[1] <= sizes[0] {
                return Err("Choose two different totals in increasing order.".into());
            }
            hand(threads, sizes)
        }
        "study" if args.len() <= 3 => study(
            threads,
            args.get(2).map_or(Ok(4), |s| s.parse()).unwrap_or(0),
        ),
        _ => Err("Use hand [workers [small_bb large_bb]] or study [workers [seeds]].".into()),
    }
}
