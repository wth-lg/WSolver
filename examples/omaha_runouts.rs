//! Run `cargo run --release --locked --example omaha_runouts`.
use chop_solver::cards::{card_name, parse_card};
use wsolver::equity::omaha::deals::{self, Options, Seat, Street};

fn main() -> Result<(), String> {
    let board = "Ah7h2c3d";
    // Holding Ks rules out the opponent's kings, freeing Kc for the river.
    // Holding Kc removes that river altogether.
    let ranges = ["KhQhJcTc,KsQhJcTc,KcQhJcTc", "KcKsJsTs:0.75,QcQsJdTd:0.25"];
    let options = Options::default();
    let estimate = deals::estimate(board, ranges, options.threads)?;
    let Some(plan) = deals::exact(board, ranges, options, &false.into())? else {
        return Ok(());
    };
    println!(
        "{board}  {} legal worlds of at most {}",
        plan.worlds().len(),
        estimate.world_bound
    );
    let king = parse_card("Kc")?;
    for group in plan.groups(Seat::Oop, Street::Turn) {
        let hand = plan
            .hand(group.key.hand)
            .unwrap()
            .cards
            .map(card_name)
            .concat();
        let mut total = 0.;
        let mut hit = 0.;
        for &i in group.worlds {
            let world = &plan.worlds()[i as usize];
            total += world.probability;
            if world.board(Street::River)[4] == king {
                hit += world.probability;
            }
        }
        println!(
            "{hand}  chance of Kc on the river  {:.3}%",
            100. * hit / total
        );
    }
    Ok(())
}
