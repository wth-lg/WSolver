//! Run `cargo run --release --locked --example late_cfr` for one seed.
//! Add `-- screen`, `-- sizes` or `-- sensitive` to reproduce a full series.
//! CSV payoffs and paired changes are big blinds per hand. A fitted
//! deviation only measures what that particular response found.

use std::{env, time::Instant};
use wsolver::table::late::{
    Options,
    Rule::{self, *},
    evaluate::{self, RECOMMENDED},
    train_rule,
};

const RULES: [Rule; 6] = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];
const SCREEN: &[u64] = &[3411, 57203, 93021, 82103, 180289, 671201];
const SIZES: &[u64] = &[
    950219, 729041, 351113, 880211, 682011, 712081, 900031, 490339,
];
const SENSITIVE: &[u64] = &[
    99991, 251009, 48013, 722269, 302297, 19243, 691509, 571829, 852703, 900009, 711011, 402319,
];

fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let methods = RULES.map(|rule| (rule, 1024));
    let sizes = [64, 128, 256, 512, 1024, 2048, 4096, 8192].map(|size| (Linear, size));
    let larger = [1024, 4096, 8192].map(|size| (Linear, size));
    let (seeds, cases, scale): (&[u64], &[(Rule, usize)], u32) = match args.as_slice() {
        [] => (&[42], &methods, 1),
        [s] if s == "screen" => (SCREEN, &methods, 1),
        [s] if s == "sizes" => (SIZES, &sizes, 1),
        [s] if s == "sensitive" => (SENSITIVE, &larger, 4),
        _ => return Err("Choose no argument, screen, sizes or sensitive.".into()),
    };
    let eval = evaluate::Options {
        fit: RECOMMENDED.fit * scale,
        test: RECOMMENDED.test * scale,
        ..RECOMMENDED
    };
    eprintln!(
        "Seconds and estimated training bytes. Payoffs in bb/hand. Smaller gains can reflect a weaker fitted response."
    );
    let warmup = Options {
        seed: 42934179,
        start: 23,
        batches: 32,
        batch_size: 1024,
        ..Options::default()
    };
    for rule in RULES {
        let _ = run(
            rule,
            warmup,
            evaluate::Options {
                fit: 65536,
                test: 16384,
                ..RECOMMENDED
            },
        )?;
    }
    println!(
        "seed,rule,batches,size,fit,test,start,train_s,eval_s,bytes,worst,mean,btn,btn_response,btn_delta,btn_se,sb,sb_response,sb_delta,sb_se,bb,bb_response,bb_delta,bb_se"
    );
    for (i, &seed) in seeds.iter().enumerate() {
        for j in 0..cases.len() {
            let (rule, batch_size) = cases[(i + j) % cases.len()];
            let opts = Options {
                seed,
                batch_size,
                batches: (1_048_576 / batch_size) as u32,
                start: if scale == 4 { 10_000_000 } else { 0 },
                ..Options::default()
            };
            println!("{}", run(rule, opts, eval)?);
        }
    }
    Ok(())
}

fn run(rule: Rule, o: Options, e: evaluate::Options) -> Result<String, String> {
    let cancel = false.into();
    let begin = Instant::now();
    let profile = train_rule(rule, o, &cancel)?.ok_or("Training stopped.")?;
    let train = begin.elapsed().as_secs_f64();
    let begin = Instant::now();
    let result = profile.evaluate(e, &cancel)?.ok_or("Evaluation stopped.")?;
    let eval = begin.elapsed().as_secs_f64();
    assert_eq!(profile.proposals(), result.training);
    assert_eq!(result.training.end, result.fit.start);
    assert_eq!(result.fit.end, result.test.start);
    let mut worst = 0_f64;
    let mut mean = 0.;
    let mut seats = String::new();
    for seat in &result.seats {
        let base = seat.baseline.ticks / 4.;
        let response = seat.deviation.ticks / 4.;
        let delta = seat.change.ticks / 4.;
        let se = seat.change.standard_error.ok_or("Missing scoring error.")? / 4.;
        worst = worst.max(delta);
        mean += delta.max(0.) / 3.;
        seats.push_str(&format!(",{base:.10},{response:.10},{delta:.10},{se:.10}"));
    }
    Ok(format!(
        "{},{rule:?},{},{},{},{},{},{train:.6},{eval:.6},{},{worst:.10},{mean:.10}{seats}",
        o.seed,
        o.batches,
        o.batch_size,
        e.fit,
        e.test,
        o.start,
        profile.training_bytes()
    ))
}
