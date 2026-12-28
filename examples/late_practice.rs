//! Run `cargo run --release --locked --example late_practice` for seed 42.
//! Add `-- all` for all 17 seeds. CSV goes to stdout and individual
//! ranking changes to stderr. A larger sampled profile can still be wrong.

use std::{env, time::Instant};
use wsolver::table::late::{
    Options,
    chart::{self, Prices},
    practice::Exercise,
    train,
};

const SEEDS: &[u64] = &[
    3810357, 4210511, 5271311, 2904813, 820019, 3910219, 6981543, 910847, 847880, 618819, 608001,
    781831, 289889, 891107, 987669, 7481301, 42,
];
const SIZES: [usize; 3] = [1024, 4096, 8192];
const TRAIN: usize = 1 << 20;
const PRICE: u32 = 1 << 19;

struct Study {
    questions: Vec<Exercise>,
    train_s: f64,
    price_s: f64,
    bytes: usize,
    observed: usize,
}

fn price(
    seed: u64,
    batch_size: usize,
    start: u64,
    count: usize,
    proposals: u32,
) -> Result<(Prices, f64, f64, usize), String> {
    let opts = Options {
        seed,
        batch_size,
        start,
        batches: (count / batch_size) as u32,
        ..Options::default()
    };
    let cancel = false.into();
    let then = Instant::now();
    let p = train(opts, &cancel)?.ok_or("Stopped training.")?;
    let train_s = then.elapsed().as_secs_f64();
    let then = Instant::now();
    let options = chart::Options {
        // Reserve the normal response fitting and scoring window.
        skip: if start == 0 { 2_359_296 } else { 0 },
        proposals,
        ..chart::Options::default()
    };
    let result = p.prices(options, &cancel)?.ok_or("Stopped pricing.")?;
    Ok((
        result,
        train_s,
        then.elapsed().as_secs_f64(),
        p.training_bytes(),
    ))
}

fn study(seed: u64, size: usize) -> Result<Study, String> {
    let (a, t, p, bytes) = price(seed, size, 0, TRAIN, PRICE)?;
    let (b, u, q, _) = price(seed, size, a.proposals.end, TRAIN, PRICE)?;
    assert_eq!(b.proposals.end, 5_505_024);
    Ok(Study {
        questions: a.practice(&b)?,
        train_s: t + u,
        price_s: p + q,
        bytes,
        observed: a
            .charts
            .iter()
            .flat_map(|c| &c.classes)
            .filter(|r| r.training.counterfactual > 0)
            .count(),
    })
}

fn report(
    seed: u64,
    size: usize,
    s: &Study,
    reference: &Study,
    held: &Prices,
) -> Result<(), String> {
    let mut same = 0;
    let mut conflict = 0;
    let mut losses = 0;
    let mut worst = 0_f64;
    let mut unsupported = 0;
    let mut low = 0;
    for q in &s.questions {
        if let Some(x) = reference
            .questions
            .iter()
            .find(|x| x.node == q.node && x.class == q.class)
        {
            if x.column == q.column {
                same += 1
            } else {
                conflict += 1
            }
        }
        let chart = held.chart(q.node).ok_or("Missing decision.")?;
        let h = chart.classes[q.class]
            .conditional
            .as_ref()
            .ok_or("No holdout price.")?;
        if h.actor_fallback + h.prefix_fallback > 0 {
            unsupported += 1;
        }
        if h.effective_samples < 100. {
            low += 1;
        }
        let best = h
            .values
            .iter()
            .map(|x| x.ticks)
            .fold(f64::NEG_INFINITY, f64::max);
        let diff = (best - h.values[q.column].ticks) / 4.;
        worst = worst.max(diff);
        if diff > 1e-10 {
            losses += 1;
            eprintln!(
                "{seed} {size} {} {} {diff} {}",
                q.node, q.class, h.effective_samples
            );
        }
    }
    println!(
        "{seed},{size},{},{:.6},{:.6},{},{},{same},{conflict},{losses},{worst:.8},{unsupported},{low}",
        s.bytes,
        s.train_s,
        s.price_s,
        s.observed,
        s.questions.len()
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let first = match args.as_slice() {
        [] => SEEDS.len() - 1,
        [x] if x == "all" => 0,
        _ => return Err("Choose no argument or all.".into()),
    };
    for size in SIZES {
        let _ = price(492928, size, 0, 65536, 16384)?;
    }
    eprintln!(
        "Changed rankings under a fresh profile. Seed, batch, node, class, bb, effective deals."
    );
    println!(
        "seed,size,bytes,two_train_s,two_price_s,observed,eligible,same,shared_conflict,holdout_losses,worst_loss_bb,holdout_prior_or_actor_fallback,holdout_low_effective"
    );
    for (i, &seed) in SEEDS.iter().enumerate().skip(first) {
        let mut cases = std::collections::BTreeMap::new();
        for j in 0..SIZES.len() {
            let size = SIZES[(i + j) % SIZES.len()];
            cases.insert(size, study(seed, size)?);
        }
        let held = price(seed, 1024, 5_505_024, 4 * TRAIN, 4 * PRICE)?.0;
        for (size, s) in &cases {
            report(seed, *size, s, &cases[&1024], &held)?;
        }
    }
    Ok(())
}
