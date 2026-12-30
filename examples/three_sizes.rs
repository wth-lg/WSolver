//! cargo run --locked --release --example three_sizes -- 3 > sizing.csv
//! Append --parallel to use spare workers and include the concurrent
//! game limit and combined memory estimate after the original columns.
//! Compare the complete four-game answer, including checks, analysis and setup.
//! Keep all limits fixed and rotate method order on each pass.
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::{
    from_json,
    postflop::update::METHODS,
    three::physical::{
        Stop,
        sizing::{Menu, Outcome},
        study::Study,
    },
};

fn run(
    mut study: Study,
    raises: bool,
    repeat: usize,
    place: usize,
    parallel: bool,
) -> Result<(), String> {
    let method = METHODS[(repeat * 4 + place + usize::from(raises)) % METHODS.len()].2;
    study.method = method.into();
    if raises {
        study.river.push_str(" / all-in");
    }
    let cancel = &AtomicBool::new(false);
    let start = Instant::now();
    let menu = {
        let plan = study.prepare_auto(cancel)?;
        Menu::at(&plan.layout, 0, plan.layout.cards().start())?
    };
    if menu.sizes() != [300, 800, 2400] {
        return Err("the CSV columns require a 3, 8 and 24 bb menu".into());
    }
    let (comparison, resources) = if parallel {
        let batch = menu.compare_batch(&study, 1, cancel, |_| {})?;
        (batch.comparison, Some((batch.limit, batch.peak_bytes)))
    } else {
        (menu.compare(&study, 1, cancel, |_| {})?, None)
    };
    let decision = comparison.rank(0.)?;
    let ms = 1000. * start.elapsed().as_secs_f64();
    let seat = comparison.seat;
    let status = match decision.outcome {
        Outcome::Ahead(i) => format!("keep_{}bb", f64::from(comparison.rows[i].sizes[0]) / 100.),
        Outcome::OffTarget => "off_target".into(),
        Outcome::Close => "close".into(),
        Outcome::Single | Outcome::Unplayed => {
            return Err("expected several distinct opening bets".into());
        }
    };
    let top_gap = decision.lead.ok_or("missing second candidate")? / 100.;
    let max_gain = decision.largest_gain / 100.;
    let games = std::iter::once(&comparison.reference).chain(&comparison.rows);
    let hits = games
        .clone()
        .filter(|game| game.stop == Stop::Target)
        .count();
    let rounds: u64 = games.clone().map(|game| u64::from(game.last.round)).sum();
    let peak = games.clone().map(|game| game.peak_bytes).max().unwrap();
    let rule = if raises { "all_in" } else { "none" };
    print!(
        "{rule},{method},{},{},{hits},{rounds},{peak},{status},{top_gap:.10},{max_gain:.10}",
        repeat + 1,
        place + 1
    );
    for game in games {
        let value = game.kept.values[seat].policy / 100.;
        let rates = game.rates.as_ref().ok_or("no opening strategy")?;
        let bet = rates[1..].iter().sum::<f64>() * 100.;
        print!(",{value:.10},{bet:.12e}");
    }
    if let Some((limit, bytes)) = resources {
        println!(",{ms:.3},{limit},{bytes}");
    } else {
        println!(",{ms:.3}");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let usage = "choose 1 to 9 repetitions, optionally followed by --parallel";
    let repeats = args
        .next()
        .unwrap_or_else(|| "1".into())
        .parse::<usize>()
        .map_err(|_| usage)?;
    let parallel = match args.next().as_deref() {
        None => false,
        Some("--parallel") => true,
        _ => return Err(usage.into()),
    };
    if !(1..=9).contains(&repeats) || args.next().is_some() {
        return Err(usage.into());
    }
    let study: Study = from_json(include_bytes!("three-study-sizing.json"))?;
    println!(
        "raises,method,repeat,place,hits,rounds,peak_bytes,status,lead_bb,largest_gain_bb,all_ev_bb,all_bet_pct,only3_ev_bb,only3_bet_pct,only8_ev_bb,only8_bet_pct,only24_ev_bb,only24_bet_pct,total_ms{}",
        if parallel {
            ",game_limit,batch_peak_bytes"
        } else {
            ""
        }
    );
    for repeat in 0..repeats {
        for place in 0..METHODS.len() {
            for raises in [false, true] {
                run(study.clone(), raises, repeat, place, parallel)?;
            }
        }
    }
    Ok(())
}
