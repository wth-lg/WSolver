//! Run with no arguments for the big blind after five limps.
//! To reproduce a comparison, use pilot, schedules or rules, optionally
//! followed by the worker count and number of seeds to keep.
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::table::{
    Action, Game, Menu,
    sampled::{
        Options, chart, evaluate,
        six::{EXAMPLE, Opening, Rule, Sampling},
    },
};

const TRAIN: usize = 491_520;
const FIT: u32 = 524_288;
const SCORE: u32 = 131_072;
const SEATS: [&str; 6] = ["utg", "hj", "co", "btn", "sb", "bb"];

fn opening() -> Result<Opening, String> {
    Ok(Opening::new(&Game {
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
    })?)
}

fn line(threads: usize) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    let p = opening()?
        .train(Options { threads, ..EXAMPLE }, &cancel)?
        .ok_or("Training stopped.")?;
    let path = std::array::from_fn::<_, 5, _>(|actor| (actor, Action::Call));
    let node = p.tree().replay(&path)?.index();
    println!("Five limps. Big blind to act in a 6 bb pot. Check for free or raise to 2.5 bb.");
    println!(
        "Linear CFR, seed {}, {} updates of {} deals, training {:?}.",
        EXAMPLE.seed,
        EXAMPLE.batches,
        EXAMPLE.batch_size,
        p.proposals()
    );
    println!(
        "Fresh deals for each estimate. Net bb include the posted blind. No rake or later betting."
    );
    for (skip, mode) in [(0, Sampling::Focused), (65536, Sampling::Uniform)] {
        let o = chart::Options {
            skip,
            threads,
            proposals: 65536,
            ..Default::default()
        };
        let c = p
            .chart_with(node, o, mode, &cancel)?
            .ok_or("Pricing stopped.")?;
        println!(
            "{mode:?}   {:?}   {} accepted",
            c.interval.proposals, c.interval.accepted
        );
        let (Some(prob), Some(v)) = (c.line_probability, c.total.conditional) else {
            println!("No observed hands at this decision.");
            continue;
        };
        println!(
            "Line {:.7}%   Effective hands {:.1}   Fully trained lines {:.2}%",
            prob * 100.,
            v.effective_samples,
            v.supported_share * 100.
        );
        if let Some(mix) = &v.mix {
            println!("Check {:.1}%   Raise {:.1}%", mix[0] * 100., mix[1] * 100.);
        }
        let price = v.difference(1, 0).ok_or("Expected a check and a raise.")?;
        println!(
            "Check {:+.4} bb   Raise {:+.4} bb   Raise minus check {:+.4} bb",
            v.values[0].ticks / 2.,
            v.values[1].ticks / 2.,
            price.ticks / 2.
        );
        if let Some(se) = price.standard_error {
            println!("Paired sampling error {:.4} bb", se / 2.);
        }
        if v.effective_samples < 100. || v.supported_share < 1. {
            println!("Study only. Check the effective count and untrained continuations.");
        }
    }
    Ok(())
}

fn run(seed: u64, threads: usize, rule: Rule, batches: u32, output: bool) -> Result<(), String> {
    let o = Options {
        seed,
        batches,
        batch_size: TRAIN / batches as usize,
        threads,
        ..EXAMPLE
    };
    let eval = evaluate::Options {
        fit: FIT,
        test: SCORE,
        threads,
        max_memory_mb: 128,
    };
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let profile = opening()?
        .train_rule(o, rule, &cancel)?
        .ok_or("Training stopped.")?;
    let train_us = start.elapsed().as_micros();
    let start = Instant::now();
    let e = profile
        .evaluate(eval, &cancel)?
        .ok_or("Evaluation stopped.")?;
    let eval_us = start.elapsed().as_micros();
    if !output {
        return Ok(());
    }
    let changes = e.seats.each_ref().map(|x| x.change.ticks * 0.5);
    let max = changes.into_iter().fold(0., f64::max);
    let mean = changes.iter().map(|x| x.max(0.)).sum::<f64>() / 6.;
    let signed = changes.iter().sum::<f64>() / 6.;
    print!(
        "{seed},{rule:?},{batches},{},{train_us},{eval_us},{FIT},{SCORE},{max:.8},{mean:.8},{signed:.8}",
        o.batch_size
    );
    for s in &e.seats {
        let se = s.change.standard_error.ok_or("Missing test error.")?;
        print!(
            ",{:.8},{:.8},{:.8},{:.8}",
            s.baseline.ticks / 2.,
            s.deviation.ticks / 2.,
            s.change.ticks / 2.,
            se / 2.
        );
    }
    println!();
    Ok(())
}
fn main() -> Result<(), String> {
    use Rule::*;
    let args: Vec<_> = env::args().skip(1).collect();
    let mode = args.first().map_or("line", String::as_str);
    let workers = args
        .get(1)
        .map_or(Ok(8), |s| s.parse())
        .map_err(|_| "Choose 1–16 workers.")?;
    if !(1..=16).contains(&workers) {
        return Err("Choose 1–16 workers.".into());
    }
    let plans = [(Linear, 120), (Linear, 15), (Linear, 60), (Linear, 30)];
    let methods = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus].map(|r| (r, 120));
    let (first, limit, cases): (u64, usize, &[(Rule, u32)]) = match mode {
        "line" if args.len() <= 2 => return line(workers),
        "pilot" => (42, 8, &plans),
        "schedules" => (1249, 24, &plans),
        "rules" => (4200, 12, &methods),
        _ => {
            return Err(
                "Use line [workers] or pilot, schedules or rules [workers] [seeds].".into(),
            );
        }
    };
    let n = args.get(2).map_or(Ok(limit), |s| s.parse()).unwrap_or(0);
    if args.len() > 3 || !(1..=limit).contains(&n) {
        return Err(format!("Choose 1–{limit} seeds."));
    }
    eprintln!(
        "Six seats at 100 bb, one 2.5 bb raise size, checkdown, no rake. {workers} workers, 128 MiB per phase."
    );
    eprintln!(
        "Per seed, train {TRAIN}, fit {FIT}, score {SCORE}. Signed values in bb. Only max and mean floor losses at zero."
    );
    // Warm up outside the measured sample, then rotate the starting case.
    run(first - 1, workers, cases[0].0, cases[0].1, false)?;
    print!("seed,rule,batches,batch_size,train_us,eval_us,fit,test,max,mean,signed");
    for seat in SEATS {
        print!(",{seat}_base,{seat}_reply,{seat}_gain,{seat}_se");
    }
    println!();
    for i in 0..n {
        for j in 0..cases.len() {
            let (rule, batches) = cases[(i + j + 1) % cases.len()];
            run(first + i as u64, workers, rule, batches, true)?;
        }
    }
    Ok(())
}
