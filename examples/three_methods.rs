//! cargo run --locked --release --example three_methods -- 3 > three.csv
//! Equal limits within each game. Compare time to a measured target separately
//! from the quality at a missed deadline. Total includes setup but not file I/O.
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::{
    from_json,
    postflop::update::METHODS,
    three::physical::{
        Stop,
        study::{EXAMPLE, Study},
    },
};

fn cases() -> Result<Vec<(&'static str, Study)>, String> {
    let flop: Study = from_json(EXAMPLE.as_bytes())?;
    let turn: Study = from_json(include_bytes!("three-study-turn.json"))?;
    let river: Study = from_json(include_bytes!("three-study-river.json"))?;
    let mut short = flop.clone();
    short.stacks_bb = ["7", "9", "6"].map(String::from);
    short.flop = "33%, all-in".into();
    short.turn = "all-in".into();
    let mut paired = flop.clone();
    paired.board = "7h 7d Js".into();
    paired.ranges = ["JcTd,8c9c", "6d7c,KdJd", "AhAd,QdTh"].map(String::from);
    paired.flop = "33%".into();
    paired.turn = "50%".into();
    let mut side = turn.clone();
    side.stacks_bb = ["0", "10", "8"].map(String::from);
    side.turn = "33%, 75%".into();
    let mut draw = turn.clone();
    draw.board = "Ks 7d 5d 8c".into();
    draw.ranges = ["KcJh,AdTd,6s6h", "8s8h,9dTd,4d6d", "AsKh,QdJd,9s9h"].map(String::from);
    draw.turn = "33%, 75%".into();
    draw.river = "50% / 2.5x, all-in".into();
    let mut flush = river.clone();
    flush.board = "As 8s 6c Jd 5s".into();
    flush.ranges = [
        "AhJh,KsTs,QsQc,7s7h",
        "KsKd,JsTs,8h8c,9s9d",
        "AdKd,KsQs,8d8h,7d9d",
    ]
    .map(String::from);
    flush.river = "33%, 100% / 2.5x / all-in".into();
    let mut deep = river.clone();
    deep.stacks_bb = ["65", "50", "60"].map(String::from);
    deep.river = "33%, 100% | 3=150% / 3x / all-in".into();
    Ok(vec![
        ("flop", flop),
        ("short", short),
        ("paired", paired),
        ("turn", turn),
        ("side", side),
        ("draw", draw),
        ("river", river),
        ("flush", flush),
        ("deep", deep),
    ])
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let usage = "supply a repetition count from 1 to 9";
    let repeats = match args.next() {
        Some(s) => s.parse::<usize>().map_err(|_| usage)?,
        None => 1,
    };
    if !(1..=9).contains(&repeats) || args.next().is_some() {
        return Err(usage.into());
    }
    let cancel = &AtomicBool::new(false);
    println!(
        "spot,repeat,method,workers,deals,entries,peak_bytes,target_pct,stop,kept_round,last_round,kept_pct,last_pct,train_ms,total_ms"
    );
    for (i, (name, mut study)) in cases()?.into_iter().enumerate() {
        for rep in 0..repeats {
            for offset in 0..METHODS.len() {
                let key = METHODS[(i + rep * 4 + offset) % METHODS.len()].2;
                study.method = key.to_owned();
                let started = Instant::now();
                let p = study.prepare(cancel)?;
                let deals = p.layout.cards().triples();
                let cells = p.layout.stats().cells;
                let bytes = p.estimate.peak_bytes();
                let r = p.layout.solve(p.options, cancel, |_| {})?;
                let ms = started.elapsed().as_secs_f64() * 1000.;
                let stop = match r.stop {
                    Stop::Rounds => "rounds",
                    Stop::Time => "time",
                    Stop::Target => "target",
                };
                println!(
                    "{name},{},{key},{},{deals},{cells},{bytes},{},{stop},{},{},{:.10},{:.10},{:.3},{ms:.3}",
                    rep + 1,
                    r.workers,
                    study.target_pct,
                    r.kept.round,
                    r.last.round,
                    r.kept.worst_pct,
                    r.last.worst_pct,
                    r.last.elapsed.as_secs_f64() * 1000.
                );
            }
        }
    }
    Ok(())
}
