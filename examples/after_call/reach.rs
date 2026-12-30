//! Evaluate a fixed policy with two different deal distributions.
use super::*;
use wsolver::table::{
    heads_up::class_index,
    sampled::{chart::Row, six::flop::Prices},
};

struct Batch<'a> {
    spot: &'a str,
    repeat: u64,
    method: &'a str,
    prices: Prices,
    ms: f64,
}

impl Batch<'_> {
    fn row(&self, label: &str, row: &Row) {
        let p = &self.prices;
        let span = &p.interval.proposals;
        print!(
            "{},{},{},{},{},{},{},{},{},{},{},{:.3}",
            self.spot,
            self.repeat,
            self.method,
            SEATS[p.actor],
            label,
            span.start,
            span.end,
            p.interval.accepted,
            row.trained,
            row.combos,
            row.reached,
            self.ms
        );
        let Some(c) = &row.conditional else {
            println!(",,,,,,,,");
            return;
        };
        let delta = c.difference(1, 0).unwrap();
        let se = delta
            .standard_error
            .map(|v| format!("{:.8}", v / 2.))
            .unwrap_or_default();
        println!(
            ",{:.2},{},{},{},{:.8},{:.8},{:.8},{se}",
            c.effective_samples,
            c.prefix_fallback,
            c.actor_fallback,
            c.suffix_fallback,
            c.values[0].ticks / 2.,
            c.values[1].ticks / 2.,
            delta.ticks / 2.
        );
    }
}

fn compare(spot: &str, s: &Study, line: &[(usize, Action)], repeats: u64) -> Result<(), String> {
    let node = s.plan().tree().replay(line)?.index();
    let id = hand()?;
    let kqo = class_index(id.into()).unwrap();
    let base = s.budgets();
    let (range, pair) = s.line_budgets();
    let stride = pair[1].skip + u64::from(pair[1].proposals) - base.range.skip;
    for i in 0..repeats {
        for focus in [i % 2 != 0, i % 2 == 0] {
            let (method, r, h) = if focus {
                ("line", range, pair)
            } else {
                ("street", base.range, base.hand)
            };
            for (j, mut o) in [r, h[0], h[1]].into_iter().enumerate() {
                let known = (j > 0).then_some(id);
                o.skip += stride * i;
                let began = Instant::now();
                let prices = if focus {
                    s.line_prices(node, known, o, &STOP)
                } else {
                    s.prices(node, known, o, &STOP)
                }?
                .ok_or("Stopped.")?;
                let ms = began.elapsed().as_secs_f64() * 1000.;
                let b = Batch {
                    spot,
                    repeat: i + 1,
                    method,
                    prices,
                    ms,
                };
                if j == 0 {
                    b.row("range", &b.prices.total);
                    b.row("KQo", &b.prices.classes[kqo]);
                } else {
                    b.row(if j == 1 { "KcQd_1" } else { "KcQd_2" }, &b.prices.total);
                }
            }
        }
    }
    Ok(())
}

pub(super) fn study(threads: usize, repeats: u64) -> Result<(), String> {
    eprintln!(
        "Seed 42 and Linear CFR stay fixed. Payouts and paired errors in bb. KQo and range share a batch. Timings cover pricing only."
    );
    println!(
        "spot,repeat,sample,actor,hand,start,end,accepted,trained,combos,reached,ms,effective,prior_fallback,actor_fallback,later_fallback,fold,call,gap,se"
    );
    let flop = run(&prepare("squeeze", threads)?, threads, Linear, 42)?;
    let mut path = vec![(5, Check), (3, RaiseTo(23))];
    compare("flop", &flop, &path, repeats)?;
    path.push((5, Call));
    let f = flop.advance(&path, parse_card("4s")?)?;
    let t = run(&Arc::new(f.plan(&[46], &[])?), threads, Linear, 42)?;
    path[1].1 = RaiseTo(46);
    compare("turn", &t, &path[..2], repeats)?;
    let start = t.advance(&path, parse_card("7c")?)?;
    let r = run(&Arc::new(start.plan(&[92], &[])?), threads, Linear, 42)?;
    compare("river", &r, &[(5, RaiseTo(92))], repeats)?;

    let multi = run(&prepare("limps", threads)?, threads, Linear, 42)?;
    let mut prior = [
        (4, Check),
        (5, Check),
        (0, Check),
        (1, Check),
        (2, Check),
        (3, RaiseTo(6)),
        (4, Call),
        (5, Call),
        (0, Call),
        (1, Call),
    ];
    compare("four_calls", &multi, &prior, repeats)?;
    prior[7].1 = Fold;
    prior[8].1 = Fold;
    compare("two_folds", &multi, &prior, repeats)
}
