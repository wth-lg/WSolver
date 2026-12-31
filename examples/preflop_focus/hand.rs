use super::{Action, Options, Rule, STOP, game, sequence};
use chop_solver::{cards::parse_card, equity::combo_index};
use rayon::ThreadPoolBuilder;
use wsolver::table::{
    external::{Refit, Schedule},
    heads_up::class_index,
};
fn describe(a: Action) -> String {
    match a {
        Action::RaiseTo(x) => format!("Raise to {:.1} bb", f64::from(x) / 2.),
        _ => format!("{a:?}"),
    }
}

pub(super) fn run(
    seats: &str,
    raises: &str,
    c: &str,
    d: &str,
    workers: &str,
) -> Result<(), String> {
    let n = seats
        .parse::<usize>()
        .ok()
        .filter(|x| (2..=9).contains(x))
        .ok_or("Use 2 to 9 seats.")?;
    let k = raises
        .parse::<usize>()
        .ok()
        .filter(|&x| x <= 4)
        .ok_or("Use 0 to 4 earlier raises.")?;
    let threads = workers
        .parse::<usize>()
        .ok()
        .filter(|x| (1..=16).contains(x))
        .ok_or("Use 1 to 16 workers.")?;
    let left = parse_card(c)?;
    let right = parse_card(d)?;
    if left == right {
        return Err("Choose two different private cards.".into());
    }
    let id = combo_index(left, right) as u16;
    let class = class_index(id as usize).unwrap();
    let g = game(n, true, 4);
    let moves = sequence(n);
    let line = &moves[..if k == 0 { 0 } else { n + k - 2 }];
    let plan = Schedule {
        opening: Options {
            threads,
            batches: 64,
            max_memory_mb: 640,
            ..Options::default()
        },
        refit: Refit::Thin,
        reply_rule: Rule::Linear,
        reply_batches: if line.is_empty() { 64 } else { 256 },
    };
    let route = plan.solve(&g, line, &STOP, |_, _| {})?.ok_or("Stopped.")?;
    let fit = route.reply;
    let pos = fit.start();
    let price = fit.pricing(&[])?;
    let seat = price.decision().actor;
    let invested = f64::from(pos.bets()[seat]) / 2.;
    let pot = f64::from(pos.bets().iter().sum::<u32>()) / 2.;
    println!("{n} seats, 100 bb each, blinds 0.5 / 1 bb, no ante or rake. No bets after preflop.");
    println!(
        "Linear sampling, seed 42. {} fits. Earlier percentages are before card removal.",
        route.stages.len()
    );
    for (i, s) in fit.fixed().steps().iter().enumerate() {
        if let Some(old) = route
            .stages
            .iter()
            .find(|v| v.at == i)
            .and_then(|v| v.before)
        {
            println!(
                "  New fit here. Earlier fallback {:.3}%, thin {:.3}%.",
                old.fallback * 100.,
                old.thin * 100.
            );
        }
        println!(
            "Seat {}  {:<20} fallback {:.3}%, thin {:.3}%",
            s.seat + 1,
            describe(s.action),
            s.fallback * 100.,
            s.thin * 100.
        );
    }
    println!(
        "Seat {} holds {c} {d}. Pot {pot:.1} bb. Already paid {invested:.1} bb.",
        seat + 1
    );
    let pool = ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let check = price
        .challenge(fit.next(), 1024, 65536, &pool, &STOP)?
        .ok_or("Stopped.")?;
    let v = price
        .estimate(id, check.test.end, 65536, &pool, &STOP)?
        .ok_or("Stopped.")?;
    let row = &price.decision().classes[class];
    println!(
        "{} visits across {} batches. Prices from {} fresh deals, effective {:.0}.",
        row.visits, row.updates, v.samples, v.effective
    );
    println!(
        "Action                   Hand     Range     Whole       Now      SE   Later fallback"
    );
    for (i, &a) in price.decision().actions.iter().enumerate() {
        let value = v.action(i).unwrap();
        let hand = row
            .strategy()
            .map_or_else(|| "unknown".into(), |s| format!("{:.2}%", s[i] * 100.));
        println!(
            "{:<20} {:>8} {:>8.2}% {:+9.4} {:+9.4} {:7.4} {:8.3}%",
            describe(a),
            hand,
            check.chart.frequencies[i] * 100.,
            value.mean / 2.,
            value.mean / 2. + invested,
            value.error / 2.,
            v.fallback(i).unwrap() * 100.
        );
        if i > 0 {
            let diff = v.difference(i, 0).unwrap();
            println!(
                "  Change from {} {:+.4} bb, paired SE {:.4} bb",
                describe(price.decision().actions[0]),
                diff.mean / 2.,
                diff.error / 2.
            );
        }
    }
    println!(
        "Missing range weight {:.4}%. Changing one move across the range on separate hands gained {:+.4} bb, paired SE {:.4} bb.",
        100. * check.chart.unobserved,
        check.gain.mean / 2.,
        check.gain.error / 2.
    );
    println!(
        "Thin includes fewer than eight updates. Fallback uses equal choices. SE covers deal sampling only. No equilibrium bound."
    );
    Ok(())
}
