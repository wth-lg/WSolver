//! Run `cargo run --release --locked --example runouts` for all rivers.
//! Append `-- As 8d 3c` to restrict fresh solves while keeping all equities.

use chop_solver::cards::{card_name, parse_card};
use wsolver::{
    navigation::Tree,
    reports::{Budget, Options, Root, Status, runouts},
};

fn show(root: &Root) {
    print!("  EV {:6.2}/{:6.2}", root.ev[0], root.ev[1]);
    for (a, p) in &root.actions {
        print!("  {:?} {} {:5.1}%", a.kind, a.amount, p * 100.);
    }
}

fn main() -> Result<(), String> {
    // Lock the turn line so its reach can be checked by hand. As and 8d
    // each appear in both ranges, with different weights.
    let parent = Tree::new(wsolver::from_json(
        br#"{
        "board":"Qs 9h 4d 2c","pot":10,"stack":25,
        "oop_range":"AsAd:0.5,KhKc,8d8s:0.25","ip_range":"AsAc:0.75,TsTd:0.5,8d8h",
        "turn":{"bet":[50],"allin":false},"river":{"bet":[50,125],"allin":false},
        "raise_cap":0,"target_exploitability":0.1,"max_iterations":1000,
        "max_memory_mb":128,"threads":2,"max_seconds":10,
        "locks":[
            {"line":[],"strategy":{"check":1}},
            {"line":["check"],"strategy":{"check":0.25,"bet:5":0.75}},
            {"line":["check","bet:5"],"strategy":{"call":0.5,"fold":0.5}}
        ]
    }"#,
    )?)?
    .solve()?;
    let cards = std::env::args()
        .skip(1)
        .map(|s| parse_card(&s))
        .collect::<Result<Vec<_>, _>>()?;
    let budget = Budget {
        target_pct: 0.05,
        max_iterations: 2000,
        max_memory_mb: 128,
        max_seconds: 2.,
        cards: (!cards.is_empty()).then_some(&cards),
    };
    let options = Options {
        strategy: Some(budget),
        ..Default::default()
    };
    let line = ["check", "bet:5", "call"];
    let report = runouts(&parent, &line, options, |_| true)?;
    println!(
        "{} {line:?}  parent {:?} gap {:.4}%  pot {}  stack {}",
        parent.tree().spot().board,
        report.parent_stop,
        report.parent_gap_pct,
        report.pot,
        report.stack
    );
    println!(
        "{} rivers. Hands, equity and EV are OOP/IP. Actions are fresh OOP root solves.",
        report.rows.len()
    );
    for row in report.rows {
        print!("{} {:6.3}%", card_name(row.card), row.probability * 100.);
        if let Some(s) = row.showdown {
            print!(
                "  {}/{}  {:5.1}%/{:5.1}%",
                s.hands[0],
                s.hands[1],
                s.equity[0] * 100.,
                s.equity[1] * 100.
            );
        }
        match row.status {
            Status::Target {
                root,
                iterations,
                gap_pct,
            } => {
                show(&root);
                println!("  Target {iterations} gap {gap_pct:.4}%");
            }
            other => println!("  {other:?}"),
        }
    }
    if let Some(s) = report.equity {
        println!(
            "Showdown equity {:.4}%/{:.4}% over {:.4}% of deals",
            s.mean[0] * 100.,
            s.mean[1] * 100.,
            s.coverage * 100.
        );
    }
    if let Some(s) = report.strategy {
        print!(
            "Fresh solves at target over {:.4}% of deals",
            s.coverage * 100.
        );
        show(&s.mean);
        println!();
    } else {
        println!("No fresh solve reached the target.");
    }
    Ok(())
}
