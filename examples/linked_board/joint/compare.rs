//! Compare three river menus on a common set of live and folded hands.
use super::{Arc, METHODS, STOP, ThreadPoolBuilder, combo_index, number, start};
use wsolver::table::{
    Action::{Call, Check, RaiseTo},
    turn as joint,
};
const LIMIT: usize = 2048 << 20;

fn price(
    plan: &Arc<joint::Plan>,
    pool: &rayon::ThreadPool,
    rounds: u32,
    order: usize,
    prefix: &str,
    ids: &[usize],
) -> Result<(), String> {
    let chips = plan.chips();
    let pot = f64::from(chips.pot);
    let bb = f64::from(chips.blind);
    for j in 0..ids.len() {
        let m = ids[(j + order) % ids.len()];
        let (method, _, key) = METHODS[m];
        let opts = joint::Options {
            method,
            rounds,
            check_every: (rounds / 8).max(1),
            target: None,
            bytes: LIMIT,
        };
        let start = std::time::Instant::now();
        let mut rows = vec![];
        let fit = plan
            .train(opts, pool, &STOP, |u| {
                if let Some(g) = u.gap {
                    rows.push((u.round, g, start.elapsed().as_secs_f64() * 1000.));
                }
            })?
            .ok_or("Solver cancelled.")?;
        let eval = fit.evaluation();
        let [x, y] = &eval.seats;
        if (x.played + y.played - pot).abs() > 1e-6
            || x.best < x.played - 1e-7
            || y.best < y.played - 1e-7
        {
            return Err("Inconsistent two-player values.".into());
        }
        let d = fit
            .inspect(0, None, pool, &STOP)?
            .ok_or("Inspection stopped.")?;
        let mix = d.mix().ok_or("No hands reach this turn.")?;
        let check = mix[0].1;
        let id = combo_index(44, 41) as u16;
        let sample = d
            .hand(id)
            .map(|h| {
                format!(
                    "{:.10},{:.10},{:.10},{:.10}",
                    h.reach,
                    h.offers[0].frequency,
                    h.offers[0].played / bb,
                    h.offers[1].played / bb
                )
            })
            .unwrap_or_else(|| ",,,".into());
        for (round, gap, ms) in rows {
            let end = if round == rounds {
                format!(
                    "{:.10},{:.10},{:.10},{:.10},{:.10},{sample}",
                    x.played / bb,
                    y.played / bb,
                    (x.best - x.played) / bb,
                    (y.best - y.played) / bb,
                    check
                )
            } else {
                ",".repeat(8)
            };
            println!(
                "{prefix},{key},{rounds},{round},{:.12},{:.12},{ms:.3},{end}",
                gap / bb,
                gap * 100. / pot
            )
        }
    }
    Ok(())
}

const HEADER: &str = "dealt,flop,turn,flop_line,river_menu,workers,pot_bb,bytes,cells,method,horizon,round,gap_bb,gap_pct_pot,training_ms,first_bb,second_bb,first_gain_bb,second_gain_bb,check,KcQd_reach,KcQd_check,KcQd_check_bb,KcQd_bet_bb";

pub(super) fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args.len() > 4 {
        return Err(
            "Use joint compare CASE [rounds] [workers] [method]. Cases run from 1 through 68."
                .into(),
        );
    }
    let order = number(args.first(), 1, 68)? - 1;
    let rounds = number(args.get(1), 64, 100000)? as u32;
    let workers = number(args.get(2), 8, 16)?;
    let ids: Vec<_> = if let Some(key) = args.get(3) {
        vec![
            METHODS
                .iter()
                .position(|x| x.2 == key)
                .ok_or("Unknown method.")?,
        ]
    } else {
        (0..METHODS.len()).collect()
    };
    let pool = ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .map_err(|e| e.to_string())?;
    let pool = &pool;
    let tests = [
        ("Qs8h3c", "4s"),
        ("Kc7c2c", "Qh"),
        ("5c5d5h", "Ts"),
        ("AdKdJd", "8c"),
        ("7c8s9s", "Th"),
        ("AcTh5d", "6d"),
        ("Jd8s6c", "2c"),
        ("AsKsQh", "7d"),
        ("TdTs2s", "3d"),
        // First used for the separate 256-round comparison.
        ("8s4d2c", "9h"),
        ("AhJc7h", "2h"),
        ("Ts9d8c", "7s"),
        ("6d6c6h", "6s"),
        ("KcQsJs", "Ac"),
        ("3d4d5d", "2d"),
        ("TcTh9h", "9s"),
        ("Ad8c3h", "As"),
    ];
    let (flop, turn) = tests[order / 4];
    let dealt = if order.is_multiple_of(2) { 2 } else { 6 };
    let bet = (order % 4 >= 2) ^ (flop == "Qs8h3c" && dealt == 6);
    let mut setup = if dealt == 6 {
        super::super::example()?
    } else {
        super::super::duel()?
    };
    let levels = setup.rounds[2].levels.clone();
    setup.preflop.schedule.opening.threads = workers;
    setup.rounds[0].config.threads = workers;
    println!("{HEADER}");
    setup.board = chop_solver::cards::parse_board(&format!("{flop}{turn}"))?;
    if setup.example.iter().any(|c| setup.board.contains(c)) {
        let mut free = (0..52).filter(|c| !setup.board.contains(c));
        setup.example = [free.next().unwrap(), free.next().unwrap()];
    }
    setup.rounds.truncate(2);
    setup.rounds[1].moves.clear();
    setup.rounds[0].moves = if bet {
        vec![Check, RaiseTo(if dealt == 6 { 49 } else { 5 }), Call]
    } else {
        vec![Check, Check]
    };
    let source = start(&setup)?;
    let q = source.joint_turn()?;
    let c = q.chance(pool, &STOP)?.ok_or("Stopped.")?;
    let cards = Arc::new(c.runouts(LIMIT, pool, &STOP)?.ok_or("Stopped.")?);
    let chips = q.chips();
    let bb = f64::from(chips.blind);
    for (i, (menu, levels)) in [
        ("bet_raise", levels.clone()),
        ("checkdown", vec![]),
        ("one_bet", levels[..1].to_vec()),
    ]
    .into_iter()
    .enumerate()
    {
        let p = joint::Plan::new(cards.clone(), chips, &q.sizes(levels)?)?;
        let p = if menu == "checkdown" {
            p.cache_checkdown(LIMIT, pool, &STOP)?.ok_or("Stopped.")?
        } else {
            p
        };
        let prefix = format!(
            "{dealt},{flop},{turn},{},{menu},{},{:.2},{},{}",
            if bet { "bet_call" } else { "checked" },
            pool.current_num_threads(),
            f64::from(chips.pot) / bb,
            p.training_bytes(),
            p.cells()
        );
        price(&Arc::new(p), pool, rounds, order + i, &prefix, &ids)?;
    }
    Ok(())
}
