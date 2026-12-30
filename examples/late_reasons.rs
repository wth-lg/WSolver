//! Run `cargo run --release --locked --example late_reasons > reasons.csv`.
//! Two training runs on different deals, with fresh prices after each.
//! Frequencies and shares are fractions. Net and adjusted margins use bb.
//! Empty fields mean the quantity is unavailable or the check stopped earlier.

use wsolver::table::{
    Action,
    late::{
        Options,
        chart::{self, Prices},
        practice::{Exercise, Skip},
        train,
    },
};

fn run(start: u64, workers: usize) -> Result<Prices, String> {
    let stop = false.into();
    let study = train(
        Options {
            start,
            batch_size: 1024,
            batches: 1024,
            threads: workers,
            ..Default::default()
        },
        &stop,
    )?
    .ok_or("Training stopped.")?;
    let checks = wsolver::table::late::evaluate::RECOMMENDED;
    let skip = if start == 0 {
        u64::from(checks.fit) + u64::from(checks.test)
    } else {
        0
    };
    study
        .prices(
            chart::Options {
                skip,
                proposals: 524_288,
                threads: workers,
                ..Default::default()
            },
            &stop,
        )?
        .ok_or_else(|| "Pricing stopped.".into())
}

fn hand(i: usize) -> String {
    const R: &[u8] = b"AKQJT98765432";
    let (a, b) = (i / 13, i % 13);
    let kind = if a == b {
        ""
    } else if a < b {
        "s"
    } else {
        "o"
    };
    format!("{}{}{kind}", R[a.min(b)] as char, R[a.max(b)] as char)
}

fn name(a: Action) -> String {
    match a {
        Action::Fold => "fold".into(),
        Action::Call => "call".into(),
        Action::Check => "check".into(),
        Action::RaiseTo(t) => format!("raise_to_{}", f64::from(t) / 4.),
    }
}

fn reason(r: Result<Exercise, Skip>) -> (&'static str, Option<f64>) {
    match r {
        Ok(e) => ("pass", Some(e.margin / 4.)),
        Err(Skip::InsufficientEdge { margin, .. }) => ("edge", Some(margin / 4.)),
        Err(Skip::FewTraining) => ("training", None),
        Err(Skip::FewPricing) => ("pricing", None),
        Err(Skip::Rare) => ("rare", None),
        Err(Skip::Mixed) => ("mix", None),
        Err(Skip::OffPath) => ("unreached", None),
        Err(Skip::Untrained) => ("unsupported", None),
        Err(Skip::Unavailable) => ("missing", None),
    }
}

fn number(value: Option<f64>) -> String {
    value.map(|x| format!("{x:.10}")).unwrap_or_default()
}

fn main() -> Result<(), String> {
    let workers = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => 4,
        [n] => n.parse().map_err(|_| "Choose 1 to 16 workers.")?,
        _ => return Err("Choose a single worker count between 1 and 16.".into()),
    };
    let a = run(0, workers)?;
    let b = run(a.proposals.end, workers)?;
    let bank = a.practice(&b)?;
    println!(
        "run,node,seat,class,hand,exercise,check,margin_bb,reached,share,effective,action,frequency,net_bb,se_bb"
    );
    for (run, p) in [(1, &a), (2, &b)] {
        for chart in &p.charts {
            let node = chart.node;
            let seat = ["BTN", "SB", "BB"][chart.actor - 3];
            for (i, row) in chart.classes.iter().enumerate() {
                let label = hand(i);
                let exercise = bank
                    .iter()
                    .find(|e| e.node == node && e.class == i)
                    .map(|e| name(e.action))
                    .unwrap_or_default();
                let (check, gap) = reason(chart.practice_check(i));
                let margin = number(gap);
                let reached = row.training.reached;
                let q = row.conditional.as_ref();
                let share = number(q.map(|x| x.share));
                let effective = number(q.map(|x| x.effective_samples));
                for (j, act) in chart.actions.iter().enumerate() {
                    let action = name(*act);
                    let frequency = number(q.and_then(|x| x.mix.as_ref()).map(|x| x[j]));
                    let net = number(q.map(|x| x.values[j].ticks / 4.));
                    let se = number(q.and_then(|x| x.values[j].standard_error).map(|x| x / 4.));
                    println!(
                        "{run},{node},{seat},{i},{label},{exercise},{check},{margin},{reached},{share},{effective},{action},{frequency},{net},{se}"
                    );
                }
            }
        }
    }
    Ok(())
}
