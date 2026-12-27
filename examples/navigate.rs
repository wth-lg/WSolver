//! Run `cargo run --release --locked --example navigate`.
//! The locks make the reach calculation reproducible. Other decisions are trained.

use wsolver::navigation::{Next, Tree};

fn main() -> Result<(), String> {
    let turn = wsolver::from_json(
        br#"{
        "board":"Qs 9h 4d 2c", "pot":10, "stack":40,
        "oop_range":"AsAd:0.5,KhKc,8d8s:0.4", "ip_range":"AhAc:0.8,TsTd:0.5,8d8h",
        "turn":{"bet":[50,400], "raise":[50]}, "raise_cap":1,
        "river":{"bet":[50], "allin":false},
        "target_exploitability":0.1, "max_iterations":500,
        "locks":[
            {"line":[], "strategy":{"check":0.5,"bet:5":0.5}},
            {"line":["check"], "strategy":{"bet:5":0.75,"check":0.25}},
            {"line":["check","bet:5"], "strategy":{"raise:15":0.25,"call":0.75}},
            {"line":["check","bet:5","raise:15"], "strategy":{"call":0.5,"fold":0.5}}
        ]
    }"#,
    )?;
    let tree = Tree::new(turn)?;
    let line = ["check", "bet:5", "raise:15", "call"];
    for i in 0..line.len() {
        let node = tree.decision(&line[..i])?;
        let choices: Vec<_> = node.choices.iter().map(|c| c.key.as_str()).collect();
        println!(
            "{} offers {}. Choose {}.",
            ["OOP", "IP"][node.player],
            choices.join(", "),
            line[i]
        );
    }
    let call = tree.decision(&line[..3])?.choice("call")?;
    assert_eq!(
        call.next,
        Next::Deal {
            pot: 40.,
            stack: 25.
        }
    );
    let solved = tree.solve()?;
    println!(
        "One turn solve returned {} decisions.",
        solved.solution().nodes.len()
    );
    let river = solved.next_spot(&line, chop_solver::cards::parse_card("8d")?)?;
    println!("{}  pot {}  stack {}", river.board, river.pot, river.stack);
    println!("OOP {}\nIP  {}", river.oop_range, river.ip_range);
    // The last card blocks both pairs of eights. Each remaining original
    // weight is multiplied by the player's own two action probabilities.
    assert_eq!(river.oop_range, "KhKc:0.125,AsAd:0.0625");
    assert_eq!(river.ip_range, "TsTd:0.1875,AhAc:0.3");
    let result = wsolver::solve(river)?;
    println!(
        "Fresh river solve stopped at {:?} after {} iterations.",
        result.stopped, result.iterations
    );
    Ok(())
}
