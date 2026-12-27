//! Run `cargo run --release --locked --example distribution`.
//! Only aces bet. Sharing the ace of spades rules out this bet.
use chop_solver::cards::{card_name, parse_card};
use wsolver::navigation::Tree;

fn main() -> Result<(), String> {
    let spot = wsolver::from_json(
        br#"{
        "board":"Qs 9h 4d 2c 6s","pot":10,"stack":40,
        "oop_range":"AsAd,KhKc:0.5","ip_range":"AsAh,TsTd:0.5",
        "river":{"bet":[],"bet_chips":[5.25],"allin":false},"raise_cap":0,
        "target_exploitability":1,"max_iterations":2,
        "locks":[
            {"line":[],"hands":"AA","strategy":{"bet:5.25":1}},
            {"line":[],"hands":"KK","strategy":{"check":1}}
        ]
    }"#,
    )?;
    let solved = Tree::new(spot)?.solve()?;
    let root = solved.distribution(0)?.unwrap();
    let ace = parse_card("As")?;
    let aa = root.hands[0].iter().find(|h| h.combo.holds(ace)).unwrap();
    let own: f64 = root.hands[0].iter().map(|h| h.reach).sum();
    println!(
        "OOP aces by own reach {:.2}%, by legal deals {:.2}%",
        100. * aa.reach / own,
        100. * aa.probability
    );

    let bet = root.decision.choice("bet:5.25")?;
    for hand in &root.hands[1] {
        let mix = root.actions_given(hand.combo.cards).unwrap();
        println!(
            "IP holds {}. OOP takes {} {:.2}% of the time.",
            hand.combo.cards.map(card_name).concat(),
            bet.key,
            100. * mix[bet.column].probability
        );
    }

    let reply = solved.tree().decision(&[&bet.key])?;
    let facing = solved.distribution(reply.index)?.unwrap();
    println!(
        "IP faces {} on {:.2}% of deals",
        bet.key,
        100. * facing.probability
    );
    for hand in &facing.hands[1] {
        println!(
            "IP {} after the bet {:.2}%",
            hand.combo.cards.map(card_name).concat(),
            100. * hand.probability
        );
    }
    // Disjoint deals have weights 0.5 (AA vs TT), 0.5 (KK vs AA), 0.25 (KK vs TT).
    assert_eq!(facing.probability, 0.5 / 1.25);
    assert_eq!(root.actions[bet.column].probability, facing.probability);
    Ok(())
}
