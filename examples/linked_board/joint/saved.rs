use super::{Arc, STOP, ThreadPoolBuilder, show};
use std::{
    fs::File,
    io::{self, Read},
};
use wsolver::table::turn::{RiverBets, TurnStudy};

pub(super) fn run(action: &str, path: &str) -> Result<(), String> {
    if action == "copy" {
        let source = match path {
            "demo" => super::super::example()?,
            "duel" => super::super::duel()?,
            other => super::super::read(other)?,
        }
        .turn_start()?;
        let data = TurnStudy {
            source,
            river: RiverBets::MatchTurn,
            method: "dcfr-plus".to_owned(),
            rounds: 64,
            workers: 8,
            memory_mib: 8192,
            goal_bp: None,
        };
        print!("{}", data.to_json()?);
        return Ok(());
    }
    let input: Box<dyn Read> = if path == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(path).map_err(|e| e.to_string())?)
    };
    let mut buf = Vec::new();
    input
        .take((TurnStudy::MAX_BYTES + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    let data = TurnStudy::from_json(&buf)?;
    let menu = match data.river {
        RiverBets::MatchTurn => "same as turn",
        RiverBets::Checkdown { cached: true } => "cached checkdown",
        RiverBets::Checkdown { cached: false } => "checkdown",
        RiverBets::Separate(..) => "separate sizes",
    };
    let board = data
        .source
        .board
        .iter()
        .copied()
        .map(super::card_name)
        .collect::<Vec<_>>()
        .concat();
    println!(
        "{board}  {}  {} rounds max  {} workers  {} MiB limit  river {menu}",
        data.method, data.rounds, data.workers, data.memory_mib
    );
    if let Some(bp) = data.goal_bp {
        println!(
            "Stop at {:.2}% of pot. Check every 8 rounds.",
            f64::from(bp) / 100.
        );
    }
    if action == "check" {
        println!(
            "Public setup valid. No training started. Private support and memory are checked when opening."
        );
        return Ok(());
    }
    let pool = ThreadPoolBuilder::new()
        .num_threads(data.workers)
        .build()
        .map_err(|e| e.to_string())?;
    let turn = data.rebuild(&STOP)?.ok_or("Stopped.")?;
    let q = turn.joint_turn()?;
    let opts = data.options(q.chips().pot)?;
    let mut ready = q
        .prepare(data.river_levels()?, &pool, &STOP)?
        .ok_or("Stopped.")?;
    if matches!(data.river, RiverBets::Checkdown { cached: true }) {
        ready.cache_checkdown(true)?;
    }
    let bytes = ready.cost().bytes();
    println!(
        "Training requires {bytes} bytes. Earlier play stays fixed. No rake. The local gap covers both remaining players and these sizes."
    );
    let p = Arc::new(ready.build(opts.bytes, &pool, &STOP)?.ok_or("Stopped.")?);
    let fit = p
        .train(opts, &pool, &STOP, |progress| {
            if let Some(gap) = progress.gap {
                println!(
                    "Round {}  gap {:.8}% of pot",
                    progress.round,
                    100. * gap / f64::from(q.chips().pot)
                );
            }
        })?
        .ok_or("Stopped.")?;
    if let Some(goal) = opts.target {
        let status = if fit.evaluation().gap() <= goal {
            "reached"
        } else {
            "missed"
        };
        println!(
            "Goal {status} after {} of {} rounds.",
            fit.rounds(),
            data.rounds
        );
    }
    show(&fit, &data.source, &pool)
}
