//! Run `cargo run --release --locked --example table_samples`.
use rayon::ThreadPoolBuilder;
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::*,
    Game, Menu, Tree,
    deals::{self, sample::Sampler},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = Game {
        stacks: vec![5, 10, 15],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![
            Menu {
                to: vec![],
                all_in: true
            };
            2
        ],
        allow_limps: true,
    };
    let tree = Tree::new(&game, 1_000)?;
    let end = tree.replay(&[(0, RaiseTo(5)), (1, Call), (2, RaiseTo(15)), (1, Call)])?;
    let hands = ["AcAh", "KcKs", "QdQs"];
    let cancel = AtomicBool::new(false);
    let table = deals::exact(&hands, 4, &cancel)?.ok_or("Cancelled")?;
    let mut exact = [0.; 3];
    for deal in table.deals() {
        for (ranks, p) in deal.weighted_orders() {
            for (value, chips) in exact.iter_mut().zip(end.settle(ranks)?.payouts) {
                *value += p * chips as f64;
            }
        }
    }

    let pool = ThreadPoolBuilder::new().num_threads(4).build()?;
    let mut sampler = Sampler::new(&hands, 42, 0)?;
    let mut total = [0_u64; 3];
    let mut accepted = 0;
    for _ in 0..16 {
        let batch = sampler
            .next_batch(32_768, &pool, &cancel)?
            .ok_or("Cancelled")?;
        accepted += batch.deals.len();
        for deal in batch.deals {
            for (value, chips) in total.iter_mut().zip(end.settle(deal.ranks())?.payouts) {
                *value += chips;
            }
        }
    }
    if accepted == 0 {
        return Err("No compatible deals. Check the ranges.".into());
    }
    let mean = total.map(|v| v as f64 / accepted as f64);
    println!("{hands:?}   Gross payouts including 5 uncalled ticks returned to seat 3");
    println!("Exact over {} boards   {exact:.5?}", table.boards_per_deal);
    println!(
        "Sample mean (seed 42, {accepted} of {} proposals)   {mean:.5?}",
        sampler.position()
    );
    Ok(())
}
