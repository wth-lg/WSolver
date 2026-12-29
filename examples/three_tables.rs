//! cargo run --locked --release --example three_tables -- 3 > tables.csv
//! Alternate order within each identical game. The paired cases use fixed
//! horizons. Only the complete river can stop early at its specified goal.
//! Time includes parsing, compilation and best replies. Peak bytes are
//! estimated solver payloads, excluding runtime and allocator overhead.
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::{
    postflop::update::Predictive::PdcfrPlus,
    table::streets::{
        Level,
        Size::{AllIn, Times, To},
        Sizes, Start,
        Street::{self, *},
    },
    three::physical::{Cards, Layout, Options, Solution, Stop},
};

struct Case<'a> {
    name: &'static str,
    street: Street,
    ranges: [&'a str; 3],
    forced: bool,
    goal: bool,
}

impl Case<'_> {
    fn layout(&self, cancel: &AtomicBool) -> Result<Layout, String> {
        let board = match self.street {
            Flop => "3h Qc 9d",
            Turn => "3h Qc 9d Tc",
            River => "3h Qc 9d Tc 5s",
            _ => unreachable!(),
        };
        let (stacks, sizes) = if self.forced {
            (vec![0, 0, 23], Sizes::default())
        } else {
            let mut river = vec![Level {
                common: vec![To(3)],
                ..Default::default()
            }];
            if self.street == River {
                river[0].common.push(AllIn);
                river.push(Level {
                    common: vec![Times(250), AllIn],
                    ..Default::default()
                });
            }
            (
                vec![17, 9, 23],
                Sizes {
                    river,
                    ..Default::default()
                },
            )
        };
        let start = Start {
            street: self.street,
            button: 2,
            stacks,
            pot: 11,
            min_bet: 1,
        };
        Cards::new(board, self.ranges, cancel)?.layout(start, &sizes, 200000, cancel)
    }
}

fn cases(full: &str) -> Vec<Case<'_>> {
    let small = "AA,KK";
    let medium = "AA,KK,AK";
    let large = "AA,KK,QQ,AK,AQ,KQ";
    let mut list = Vec::new();
    for (name, ranges) in [
        ("narrow", [small; 3]),
        ("three_pairs", ["AA,KK,QQ"; 3]),
        ("four_pairs", ["AA,KK,QQ,JJ"; 3]),
        ("suited", ["AA,KK,QQ,AKs,KQs"; 3]),
        ("two_tight", [full, small, "TT"]),
        ("pairs", ["AA,KK,QQ,JJ,TT"; 3]),
        ("overlap", [medium; 3]),
        ("varied", ["AA,KK,QQ,AK,AQs"; 3]),
        ("wide", [large; 3]),
        ("uneven", [full, "AA,KK,QQ", "TT,99"]),
        ("singleton", [full, "AhAd", "KhKd"]),
    ] {
        list.push(Case {
            name,
            street: River,
            ranges,
            forced: false,
            goal: false,
        });
    }
    for (name, ranges) in [("one_turn", [medium; 3]), ("wide_turn", [large; 3])] {
        list.push(Case {
            name,
            street: Turn,
            ranges,
            forced: false,
            goal: false,
        });
    }
    for (name, street, ranges) in [
        ("all_in_turn", Turn, [large; 3]),
        ("all_in_flop", Flop, [medium; 3]),
    ] {
        list.push(Case {
            name,
            street,
            ranges,
            forced: true,
            goal: false,
        });
    }
    list.push(Case {
        name: "complete",
        street: River,
        ranges: [full; 3],
        forced: false,
        goal: true,
    });
    list
}

fn result<T>(s: Solution<T>, time: Instant) -> String {
    let stop = match s.stop {
        Stop::Target => "target",
        Stop::Rounds => "rounds",
        Stop::Time => "time",
    };
    format!(
        "{stop},{},{},{:.9},{:.6},{:.6}",
        s.kept.round,
        s.last.round,
        s.kept.worst_pct,
        s.last.elapsed.as_secs_f64() * 1000.,
        time.elapsed().as_secs_f64() * 1000.
    )
}

fn run(c: &Case<'_>, rep: usize, scan: bool) -> Result<(), String> {
    let cancel = &AtomicBool::new(false);
    let started = Instant::now();
    let l = c.layout(cancel)?;
    let [a, b, d] = l.cards().hands().each_ref().map(Vec::len);
    let o = Options {
        method: PdcfrPlus.into(),
        rounds: if c.goal { 1200 } else { 6 },
        check_every: if c.goal { 25 } else { 6 },
        target_pct: if c.goal { 0.5 } else { 0. },
        memory_mib: 512,
        workers: 6,
        time_limit: None,
    };
    let name = if scan { "scan" } else { "deals" };
    let stem = format!(
        "{},{rep},{name},{a},{b},{d},{},{},{},{}",
        c.name,
        l.cards().triples(),
        l.stats().visits,
        o.rounds,
        o.target_pct
    );
    let quote = if scan {
        l.estimate_scanned(o)
    } else {
        l.estimate(o)
    };
    let q = match quote.and_then(|q| q.check(o.memory_mib).map(|_| q)) {
        Ok(q) => q,
        Err(reason) => {
            eprintln!("{} {name} skipped. {reason}", c.name);
            println!("{stem},,,,skipped,,,,,");
            return Ok(());
        }
    };
    let fields = if scan {
        result(
            l.compile_scanned(o.workers, o.memory_mib, cancel)?
                .solve(o, cancel, |_| {})?,
            started,
        )
    } else {
        result(
            l.compile(o.workers, o.memory_mib, cancel)?
                .solve(o, cancel, |_| {})?,
            started,
        )
    };
    println!(
        "{stem},{},{},{},{fields}",
        q.solve.workers,
        q.solve.visits,
        q.peak_bytes()
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let usage = "supply one repeat count from 1 to 9";
    let repeats = match args.next() {
        None => 1,
        Some(x) => x.parse::<usize>().map_err(|_| usage)?,
    };
    if args.next().is_some() || !(1..=9).contains(&repeats) {
        return Err(usage.into());
    }
    let ranks = b"AKQJT98765432";
    let mut all = Vec::new();
    for (i, &x) in ranks.iter().enumerate() {
        for &y in &ranks[i..] {
            all.push(format!("{}{}", x as char, y as char));
        }
    }
    let full = all.join(",");
    println!(
        "case,repeat,table,hands1,hands2,hands3,deals,dense_visits,rounds,target_pct,workers,max_visits,peak_bytes,stop,kept_round,last_round,kept_pct,train_ms,total_ms"
    );
    for (i, c) in cases(&full).iter().enumerate() {
        for rep in 1..=repeats {
            let first = (i + rep) % 2 == 0;
            run(c, rep, first)?;
            run(c, rep, !first)?;
        }
    }
    Ok(())
}
