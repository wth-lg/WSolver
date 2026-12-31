//! Measure a possible switch at one preflop decision. All lines get
//! checked down after preflop. Whole-hand payoffs use two ticks per bb.
//! Run `cargo run --release --example preflop_focus -- quick`.
//! `compare` uses ten seeds, `validate` six more at four budgets,
//! and `draw` measures the earlier range sampler separately.
//! `hand 6 3 Kc Qd 8` studies K♣ Q♦ with six seats after three raises.
#[path = "preflop_focus/hand.rs"]
mod hand;
use wsolver::table::{
    Action, Game, Menu,
    external::{Dealing, Options, Rule, train},
};
fn game(n: usize, limps: bool, depth: usize) -> Game {
    Game {
        stacks: vec![200; n],
        button: if n == 2 { 0 } else { n - 3 },
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: [5, 20, 48, 110, 200][..depth]
            .iter()
            .map(|&to| Menu {
                to: vec![to],
                all_in: false,
            })
            .collect(),
        allow_limps: limps,
    }
}
use std::sync::atomic::AtomicBool;
static STOP: AtomicBool = AtomicBool::new(false);
use Action::*;
fn sequence(n: usize) -> Vec<Action> {
    let mut seq = vec![RaiseTo(5)];
    seq.extend(std::iter::repeat_n(Fold, n - 2));
    seq.extend([RaiseTo(20), RaiseTo(48), RaiseTo(110)]);
    seq
}

use rayon::ThreadPoolBuilder;
use std::time::Instant;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (seeds, budgets): (&[u64], &[u32]) = match args.as_slice() {
        [mode, seats, raises, c, d, workers] if mode == "hand" => {
            return hand::run(seats, raises, c, d, workers);
        }
        [] => (&[42], &[64]),
        [mode] if mode == "quick" => (&[42], &[64]),
        [mode] if mode == "compare" => (
            &[
                42, 832754, 314933, 194301, 6732, 941337, 417208, 617299, 64684, 873322,
            ],
            &[64],
        ),
        [mode] if mode == "validate" => (
            &[700298, 174902, 907243, 133537, 887673, 760422],
            &[16, 64, 256, 1024],
        ),
        [mode] if mode == "draw" => return draw(),
        _ => return Err("Use quick, compare, validate, draw or hand 6 3 Kc Qd 8.".into()),
    };

    let pool = ThreadPoolBuilder::new().num_threads(8).build().unwrap();
    println!(
        "seed,seats,raise_depth,rule,batches,base_us,fit_us,check_us,rows,accepted,effective,minimum,median,test_eff,orig_ticks,change_ticks,gain_ticks,paired_se,unseen,later_orig,later_new,fold,call,raise,chart_unseen,highest_prior_fallback"
    );
    for (i, seed) in seeds.iter().copied().enumerate() {
        for n in [2, 6, 9] {
            let g = game(n, true, 4);
            let opt = Options {
                seed,
                batches: 64,
                max_memory_mb: 640,
                ..Options::default()
            };
            let t = Instant::now();
            let m = train(&g, opt, &STOP)?.unwrap();
            let base = t.elapsed().as_micros();
            let line = sequence(n);
            for (k, depth) in [1, 3].into_iter().enumerate() {
                let seq = &line[..n - 1 + depth - 1];
                let mut rules = [
                    Rule::Linear,
                    Rule::Classic,
                    Rule::Plus,
                    Rule::LinearPlus,
                    Rule::Discount,
                    Rule::DiscountPlus,
                ];
                rules.rotate_left((i + n + k) % 6);
                for &batches in budgets {
                    for rule in rules {
                        let o = Options {
                            start: m.next()
                                + (if budgets.len() == 1 { 524288 } else { 2097152 }) * k as u64,
                            batches,
                            rule,
                            max_memory_mb: 96,
                            ..opt
                        };
                        let t = Instant::now();
                        let r = m
                            .focus(seq, o, Dealing::Sequential, &STOP, |_| {})?
                            .unwrap();
                        let fit = t.elapsed().as_micros();
                        let mut counts: Vec<_> =
                            r.decision(&[])?.classes.iter().map(|h| h.visits).collect();
                        counts.sort();
                        let test = if budgets.len() == 1 {
                            r.next()
                        } else {
                            o.start + 1048576
                        };
                        let t = Instant::now();
                        let c = r
                            .pricing(&[])?
                            .challenge(test, 512, 65536, &pool, &STOP)?
                            .unwrap();
                        let check = t.elapsed().as_micros();
                        let f = &c.chart.frequencies;
                        let fallback = r
                            .fixed()
                            .steps()
                            .iter()
                            .map(|s| s.fallback)
                            .fold(0., f64::max);
                        println!(
                            "{seed},{n},{depth},{rule:?},{},{base},{fit},{check},{},{},{:.6},{},{},{:.6},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9}",
                            o.batches,
                            r.rows(),
                            r.accepted(),
                            r.effective(),
                            counts[0],
                            counts[84],
                            c.effective,
                            c.original.mean,
                            c.changed.mean,
                            c.gain.mean,
                            c.gain.error,
                            c.unseen,
                            c.later[0],
                            c.later[1],
                            f[0],
                            f[1],
                            f[2],
                            c.chart.unobserved,
                            fallback
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

fn draw() -> Result<(), String> {
    println!("seed,seats,raise_depth,rule,dealing,attempts,kept,ess,minimum,median,micros");
    for seed in [42, 832754, 314933, 194301, 6732] {
        for n in [2, 6, 9] {
            let g = game(n, true, 4);
            let opt = Options {
                seed,
                batches: 64,
                max_memory_mb: 640,
                ..Options::default()
            };
            let m = train(&g, opt, &STOP)?.unwrap();
            let line = sequence(n);
            for (k, depth) in [1, 3].into_iter().enumerate() {
                let seq = &line[..n - 1 + depth - 1];
                for (j, rule) in [Rule::Linear, Rule::Discount, Rule::DiscountPlus]
                    .into_iter()
                    .enumerate()
                {
                    let o = Options {
                        start: m.next() + 65536 * (3 * k + j) as u64,
                        rule,
                        max_memory_mb: 96,
                        ..opt
                    };
                    let mut modes = [Dealing::Reject, Dealing::Sequential];
                    if (seed + j as u64) % 2 == 1 {
                        modes.reverse();
                    }
                    for how in modes {
                        let t = Instant::now();
                        let r = m.focus(seq, o, how, &STOP, |_| {})?.unwrap();
                        let us = t.elapsed().as_micros();
                        let mut counts: Vec<_> =
                            r.decision(&[])?.classes.iter().map(|h| h.visits).collect();
                        counts.sort();
                        println!(
                            "{seed},{n},{depth},{rule:?},{how:?},65536,{},{:.6},{},{},{us}",
                            r.accepted(),
                            r.effective(),
                            counts[0],
                            counts[84]
                        );
                    }
                }
            }
        }
    }
    Ok(())
}
