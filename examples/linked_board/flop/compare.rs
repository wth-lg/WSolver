use super::{FlopStudy, Instant, STOP, ThreadPoolBuilder, card_name};
use wsolver::{postflop::update::METHODS, table::external::board::presets};
const HELP: &str = "Use flop compare CASE [rounds] [workers] [all|method] [compact|double]. Odd cases 1–33 use every turn. Even cases 2–34 condition on two turns.";
const HEADER: &str = "case,players,flop,turn_set,pot_ticks,method,rounds,workers,history,bytes,cells,round,gap_ticks,gap_pct,elapsed_ms,first_gain,second_gain,first_value,second_value,check_pct";

fn example(id: usize) -> Result<FlopStudy, String> {
    let large = id.is_multiple_of(2);
    let base = presets::turn_case(presets::turn_number((id - 1) / 2, large, false)?)?;
    let mut turns = vec![];
    if large {
        turns.push(base.board[3]);
        let other = (0..52)
            .rev()
            .find(|c| !base.board.contains(c) && !base.example.contains(c))
            .unwrap();
        turns.push(other);
    }
    FlopStudy::half_pot(base, turns)
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let count = |i: usize, default: usize, limit: usize| -> Result<usize, String> {
        let k = if let Some(a) = args.get(i) {
            a.parse().map_err(|_| HELP)?
        } else {
            default
        };
        if k == 0 || k > limit {
            return Err(HELP.into());
        }
        Ok(k)
    };
    if args.is_empty() || args.len() > 5 {
        return Err(HELP.into());
    }
    let id = count(0, 1, 34)?;
    let mut d = example(id)?;
    d.rounds = count(1, 64, 512)? as u32;
    d.workers = count(2, 8, 16)?;
    let selected = args.get(3).map_or("all", String::as_str);
    if selected != "all" && !METHODS.iter().any(|m| m.2 == selected) {
        return Err(HELP.into());
    }
    d.compact = match args.get(4).map(String::as_str) {
        None | Some("compact") => true,
        Some("double") => false,
        _ => return Err(HELP.into()),
    };
    d.memory_mib = 6144;
    let pool = ThreadPoolBuilder::new()
        .num_threads(d.workers)
        .build()
        .map_err(|e| e.to_string())?;
    let p = d.prepare(&pool, &STOP)?.ok_or("Stopped.")?;
    let pot = p.start().chips().pot;
    let mut opts = d.options(pot)?;
    opts.check_every = (opts.rounds / 8).max(1);
    let g = p
        .build(opts.bytes, d.compact, &pool, &STOP)?
        .ok_or("Stopped.")?;
    let scope = if p.budget().complete {
        "full".to_owned()
    } else {
        d.turns
            .iter()
            .copied()
            .map(card_name)
            .collect::<Vec<_>>()
            .join("+")
    };
    let title = format!(
        "{id},{},{},{scope},{pot}",
        p.start().players(),
        g.board().map(card_name).concat()
    );
    let storage = if d.compact { "compact" } else { "double" };
    println!("{HEADER}");
    for j in 0..METHODS.len() {
        let (rule, _, slug) = METHODS[(id - 1 + j) % METHODS.len()];
        if selected != "all" && slug != selected {
            continue;
        }
        opts.method = rule;
        let start = Instant::now();
        let mut rows = vec![];
        let progress = |r: wsolver::table::turn::Progress| {
            if let Some(gap) = r.gap {
                rows.push((r.round, gap, start.elapsed().as_secs_f64() * 1000.))
            }
        };
        let s = if d.compact {
            g.train_compact(opts, &pool, &STOP, progress)
        } else {
            g.train(opts, &pool, &STOP, progress)
        }?
        .ok_or("Stopped.")?;
        let [a, b] = &s.evaluation().seats;
        if (a.played + b.played - f64::from(pot)).abs() > 1e-7 {
            return Err("Check card weights and payments.".into());
        }
        let check = g.hands()[0]
            .iter()
            .map(|h| s.strategy()[g.cell(0, &[], h.combo, 0).unwrap()] * h.probability)
            .sum::<f64>()
            * 100.;
        for (round, gap, ms) in rows {
            let pct = 100. * gap / f64::from(pot);
            print!(
                "{title},{slug},{},{},{storage},{},{},{round},{gap:.10},{pct:.9},{ms:.4}",
                opts.rounds,
                d.workers,
                p.bytes(d.compact),
                g.budget().cells
            );
            if round == opts.rounds {
                println!(
                    ",{:.10},{:.10},{:.10},{:.10},{check:.8}",
                    (a.best - a.played).max(0.),
                    (b.best - b.played).max(0.),
                    a.played,
                    b.played
                );
            } else {
                println!(",,,,,")
            }
        }
    }
    Ok(())
}
