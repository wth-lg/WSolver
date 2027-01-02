//! For example, `joint demo 64 8 dcfr-plus saved`. The river card in a
//! complete study is hidden. Only its betting menu can be reused.
#[path = "joint/compare.rs"]
mod compare;
#[path = "joint/saved.rs"]
mod saved;
use super::{BoardStudy, Level, Size, card_name, combo_index};
use rayon::{ThreadPool, ThreadPoolBuilder};
use std::sync::{Arc, atomic::AtomicBool};
use wsolver::{
    postflop::update::METHODS,
    table::{
        Action,
        external::board::Board,
        turn::{Options, Solution},
    },
};

const HELP: &str = "Use joint copy demo|duel|BOARD, joint open FILE, joint check FILE, joint compare CASE [rounds] [workers] [method] or joint demo|duel|FILE [rounds] [workers] [method] [saved|half|checkdown] [MiB]";
static STOP: AtomicBool = AtomicBool::new(false);

fn number(value: Option<&String>, default: usize, limit: usize) -> Result<usize, String> {
    let Some(v) = value else { return Ok(default) };
    v.parse()
        .ok()
        .filter(|x| (1..=limit).contains(x))
        .ok_or_else(|| format!("Use a number from 1 to {limit}. {HELP}"))
}

fn start(study: &BoardStudy) -> Result<Board, String> {
    study.validate()?;
    let s = &study.preflop;
    let pre = s
        .schedule
        .solve(&s.game, &s.line, &STOP, |_, _| {})?
        .ok_or("Preflop stopped.")?;
    study
        .rebuild_turn(&pre.reply, &STOP, |_| {})?
        .ok_or_else(|| "Flop stopped.".into())
}

fn show(s: &Solution, study: &BoardStudy, pool: &ThreadPool) -> Result<(), String> {
    let p = s.plan();
    let q = p.runouts().chance();
    let chips = p.chips();
    let bb = f64::from(chips.blind);
    let e = s.evaluation();
    let [x, y] = &e.seats;
    let gain = |a: &wsolver::table::turn::Values| (a.best - a.played).max(0.) / bb;
    println!(
        "Response gains {:.8} and {:.8} bb. Local gap {:.8} bb ({:.6}% of pot).",
        gain(x),
        gain(y),
        e.gap() / bb,
        e.gap() * 100. / f64::from(chips.pot)
    );
    let [a, b] = q.seats();
    println!(
        "Seat {} acts first. Seat {} acts last. Pot {:.2} bb.",
        a + 1,
        b + 1,
        f64::from(chips.pot) / bb
    );
    let d = s
        .inspect(0, None, pool, &STOP)?
        .ok_or("Inspection stopped.")?;
    let pair = combo_index(study.example[0], study.example[1]) as u16;
    let hand = d.hand(pair);
    let name = study.example.map(card_name).concat();
    let paid = f64::from(chips.paid[0]) / bb;
    println!(
        "Seat {} already paid {paid:.4} bb. Net includes that payment.",
        a + 1
    );
    if hand.is_none() {
        println!("{name} has no support at this turn. Showing only the range.")
    }
    for (i, (action, probability)) in d
        .mix()
        .ok_or("No hands reach the turn.")?
        .into_iter()
        .enumerate()
    {
        let label = match action {
            Action::RaiseTo(to) => format!("Bet {:.2} bb", f64::from(to) / bb),
            _ => format!("{action:?}"),
        };
        print!("{label}  range {:.5}%", probability * 100.);
        if let Some(h) = hand {
            let m = &h.offers[i];
            let from = m.played / bb;
            print!(
                "  {name} {:.5}%  net {:+.6}  from here {:+.6} bb",
                100. * m.frequency,
                from - paid,
                from
            );
        }
        println!();
    }
    Ok(())
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    if let [action, rest @ ..] = args
        && matches!(action.as_str(), "open" | "copy" | "check")
    {
        let [path] = rest else {
            return Err(HELP.into());
        };
        return saved::run(action, path);
    }
    if let [key, rest @ ..] = args
        && key == "compare"
    {
        return compare::run(rest);
    }
    if args.is_empty() || args.len() > 6 {
        return Err(HELP.into());
    }
    let rounds = number(args.get(1), 64, 100000)? as u32;
    let workers = number(args.get(2), 8, 16)?;
    let method = args.get(3).map_or("dcfr-plus", String::as_str);
    let &(rule, label, _) = METHODS.iter().find(|m| m.2 == method).ok_or_else(|| {
        format!(
            "Methods available are {}.",
            METHODS.iter().map(|m| m.2).collect::<Vec<_>>().join(", ")
        )
    })?;
    let menu = args.get(4).map_or("saved", String::as_str);
    let bytes = number(args.get(5), 1024, 8192)? << 20;
    let mut study = match args[0].as_str() {
        "demo" => super::example()?,
        "duel" => super::duel()?,
        path => super::read(path)?,
    };
    let levels = match menu {
        "saved" => study
            .rounds
            .get(2)
            .ok_or("For a file ending on the turn select half or checkdown.")?
            .levels
            .clone(),
        "half" => vec![Level {
            common: vec![Size::Pot(5000)],
            ..Level::default()
        }],
        "checkdown" => vec![],
        _ => return Err(HELP.into()),
    };
    study.preflop.schedule.opening.threads = workers;
    study.rounds[0].config.threads = workers;
    let pool = ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let t = start(&study)?;
    let q = t.joint_turn()?;
    let game = q.prepare(levels, &pool, &STOP)?.ok_or("Stopped.")?;
    let cost = game.cost();
    let board = game.chance().board().map(card_name).concat();
    println!(
        "{board}  {label}  {rounds} rounds  river {menu}  {} action entries  {} training bytes",
        cost.cells,
        cost.bytes()
    );
    println!(
        "Earlier play stays fixed. No rake. The gap covers these two players and these sizes only."
    );
    let plan = Arc::new(game.build(bytes, &pool, &STOP)?.ok_or("Stopped.")?);
    let opts = Options {
        method: rule,
        rounds,
        check_every: 0,
        target: None,
        bytes,
    };
    let s = plan.train(opts, &pool, &STOP, |_| {})?.ok_or("Stopped.")?;
    show(&s, &study, &pool)
}
