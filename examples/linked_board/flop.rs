#[path = "flop/compare.rs"]
mod compare;
#[path = "flop/path.rs"]
mod path;
use super::{card_name, combo_index};
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::{
    fs::File,
    io::{self, Read},
    sync::atomic::AtomicBool,
    time::Instant,
};
use wsolver::table::{
    Action,
    turn::flop::{FlopStudy, Precision, Prepared, Solution},
};

const HELP: &str = "Use flop path FILE [1|2|4s|...], flop compare CASE [rounds] [workers] [all|method] [compact|double|small], flop demo|duel, flop copy demo|duel|BOARD, flop example CASE, flop check FILE or flop open FILE. Use - for standard input.";
static STOP: AtomicBool = AtomicBool::new(false);

fn lesson(name: &str) -> Result<FlopStudy, String> {
    match name {
        "demo" => FlopStudy::lesson(true),
        "duel" => FlopStudy::lesson(false),
        _ => FlopStudy::half_pot(super::read(name)?, vec![]),
    }
}
fn read(name: &str) -> Result<FlopStudy, String> {
    let stream: Box<dyn Read> = if name == "-" {
        Box::new(io::stdin())
    } else {
        Box::new(File::open(name).map_err(|e| e.to_string())?)
    };
    let mut data = vec![];
    stream
        .take((FlopStudy::MAX_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    FlopStudy::from_json(&data)
}

fn describe(d: &FlopStudy, p: &Prepared) {
    let b = p.budget();
    let c = p.start().chips();
    let [a, z] = p.start().deal().seats();
    let bb = f64::from(c.blind);
    println!(
        "{}  {} players dealt in. Seats {} and {}. Pot {:.2} bb. No rake.",
        p.start().deal().flop().map(card_name).concat(),
        p.start().players(),
        a + 1,
        z + 1,
        f64::from(c.pot) / bb
    );
    if b.complete {
        println!("Full deck. {} supported turns. All legal rivers.", b.turns);
    } else {
        let cards = d
            .turns
            .iter()
            .copied()
            .map(card_name)
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "Restricted turns [{cards}]. {} supported. Flop ranges are conditioned on this set. All legal rivers.",
            b.turns
        );
    }
    let mib = |x: usize| x as f64 / 1048576.;
    println!(
        "{} betting nodes. {} and {} starting hands. {:.1} MiB compact or {:.1} MiB double. Limit {} MiB.",
        b.nodes,
        b.hands[0],
        b.hands[1],
        mib(b.compact_bytes()),
        mib(b.bytes()),
        d.memory_mib
    );
    println!(
        "Small {:.1} MiB. This also rounds current turn and river probabilities. Prices use double precision.",
        mib(b.training_bytes(Precision::Small))
    );
    if b.folds > 0 {
        let layout = if b.indexed {
            "Shared index"
        } else {
            "Direct rows"
        };
        println!(
            "Folded cards. {layout}. Direct {:.1} MiB. Shared {:.1} MiB.",
            mib(b.storage_in(false, d.precision())),
            mib(b.storage_in(true, d.precision()))
        );
    }
    println!(
        "Preflop policy fixed. Round limit {}. Method {}. Workers {}. {} history.",
        d.rounds,
        d.method,
        d.workers,
        d.precision().label()
    );
}

fn show(s: &Solution, d: &FlopStudy, pool: &ThreadPool) -> Result<(), String> {
    let e = s.evaluation();
    let c = s.game().chips();
    let bb = f64::from(c.blind);
    let [x, y] = e.seats.each_ref().map(|v| (v.best - v.played).max(0.) / bb);
    println!(
        "Round {}. Gains {x:.7} and {y:.7} bb. Local gap {:.7} bb ({:.7}% of this pot).",
        s.rounds(),
        e.gap() / bb,
        e.gap() * 100. / f64::from(c.pot)
    );
    let r = s.read(0, &[], pool, &STOP)?.ok_or("No opening decision.")?;
    let cards = d.source.example;
    let name = cards.map(card_name).concat();
    let hand = r.hand(combo_index(cards[0], cards[1]) as u16);
    println!("Already paid {:.2} bb. Stack {:.2} bb.", r.paid(), r.left());
    if hand.is_none() {
        println!("{name} is blocked or absent. Range only.")
    }
    for (i, price) in r
        .range()
        .ok_or("No hands reached the flop.")?
        .into_iter()
        .enumerate()
    {
        let label = match price.action {
            Action::RaiseTo(_) => format!("Bet {:.2} bb", price.add),
            a => format!("{a:?}"),
        };
        print!("{label}  range {:.5}%", 100. * price.frequency);
        if let Some(h) = &hand {
            let p = h[i];
            print!(
                "  {name} {:.5}%  net {:+.6}  from here {:+.6}  loss {:.6} bb",
                100. * p.frequency,
                p.net,
                p.from_here,
                p.loss
            );
        }
        println!();
    }
    Ok(())
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    if let [cmd, rest @ ..] = args
        && cmd == "compare"
    {
        return compare::run(rest);
    }
    let path = match args {
        [cmd, _, moves @ ..] if cmd == "path" => Some(moves),
        _ => None,
    };
    let (check, d) = match args {
        [cmd, file, ..] if cmd == "path" => (false, read(file)?),
        [a] if matches!(a.as_str(), "duel" | "demo") => (false, lesson(a)?),
        [a, b] if a == "example" => {
            let id = b.parse::<usize>().map_err(|_| HELP)?;
            print!("{}", FlopStudy::numbered(id)?.to_json()?);
            return Ok(());
        }
        [a, b] if a == "copy" => {
            print!("{}", lesson(b)?.to_json()?);
            return Ok(());
        }
        [a, b] if a == "check" || a == "open" => (a == "check", read(b)?),
        _ => return Err(HELP.into()),
    };
    let pool = ThreadPoolBuilder::new()
        .num_threads(d.workers)
        .build()
        .map_err(|e| e.to_string())?;
    let p = d.prepare(&pool, &STOP)?.ok_or("Preflop cancelled.")?;
    describe(&d, &p);
    let o = d.options(p.start().chips().pot)?;
    if p.budget().training_bytes(d.precision()) > o.bytes {
        return Err("This study exceeds the selected memory limit.".into());
    }
    if check {
        println!("No flop training started.");
        return Ok(());
    }
    let g = p
        .build_in(o.bytes, d.precision(), &pool, &STOP)?
        .ok_or("Setup cancelled.")?;
    let start = Instant::now();
    let progress = |_: wsolver::table::turn::Progress| {};
    let solved = g
        .train_in(d.precision(), o, &pool, &STOP, progress)?
        .ok_or("Training cancelled.")?;
    println!(
        "Training and evaluation {:.3} s.",
        start.elapsed().as_secs_f64()
    );
    if let Some(moves) = path {
        path::walk(&solved, &d, &pool, moves)
    } else {
        show(&solved, &d, &pool)
    }
}
