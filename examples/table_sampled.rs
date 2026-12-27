//! Run `cargo run --release --locked --example table_sampled -- toy`.
//! Replace toy with a seat count (2–9) for wider ranges. Optionally append
//! a seed, batch count, proposals per batch and worker count, in that order.
use chop_solver::{cards::card_name, equity::combo_cards};
use std::{env, sync::atomic::AtomicBool, time::Instant};
use wsolver::table::{Game, Menu, Tree, deals, sampled};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| "3".into());
    let toy = mode == "toy";
    let seats = if toy { 2 } else { mode.parse::<usize>()? };
    if !(2..=9).contains(&seats) {
        return Err("Choose toy or 2–9 seats.".into());
    }
    let rounds = match seats {
        _ if toy => 16_000,
        2..=3 => 300,
        4..=6 => 80,
        _ => 16,
    };
    let options = sampled::Options {
        seed: args.next().map(|v| v.parse()).transpose()?.unwrap_or(42),
        batches: args
            .next()
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(rounds),
        batch_size: args
            .next()
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(if toy { 128 } else { 512 }),
        threads: args.next().map(|v| v.parse()).transpose()?.unwrap_or(8),
        ..Default::default()
    };
    if args.next().is_some() {
        return Err("Expected [toy|seats] [seed] [batches] [batch size] [workers]".into());
    }
    let ranges = if toy {
        vec!["AcAh,7c2d", "KcKs"]
    } else {
        vec!["22+,AK,KQ,QJ,JT,T9,98,87,76,65,54,43,32,A2:0.5,ATs+,KTs+"; seats]
    };
    let shove = Menu {
        to: vec![],
        all_in: true,
    };
    let game = Game {
        stacks: if seats == 3 {
            vec![11, 16, 21]
        } else {
            vec![10; seats]
        },
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: u32::from(!toy),
        raises: if seats == 3 {
            vec![
                Menu {
                    to: vec![5],
                    all_in: true,
                },
                shove,
            ]
        } else {
            vec![shove]
        },
        allow_limps: seats == 3,
    };
    let tree = Tree::new(&game, 4096)?;
    let estimate = deals::estimate(&ranges)?;
    println!(
        "{} nodes, {} candidate deals (exact limit {})",
        tree.node_count(),
        estimate.candidates,
        estimate.limit
    );
    println!("Chance-sampled linear CFR, training only. {options:?}");
    let start = Instant::now();
    let r = sampled::solve(&tree, &ranges, options, &AtomicBool::new(false))?.ok_or("Cancelled")?;
    let seconds = start.elapsed().as_secs_f64();
    println!(
        "Proposals {:?}, {} accepted, {} collisions, {} updates, {} empty batches",
        r.proposals, r.accepted, r.collisions, r.iterations, r.empty_batches
    );
    println!(
        "{seconds:.3} s, {:.0} accepted deals/s",
        f64::from(r.accepted) / seconds
    );
    if r.iterations == 0 {
        return Err("No accepted deals. All strategies are uniform fallbacks.".into());
    }
    for seat in 0..seats {
        let Some(d) = r.decisions.iter().find(|d| d.actor == seat) else {
            continue;
        };
        let observed = d
            .hands
            .iter()
            .filter(|h| h.coverage.counterfactual > 0)
            .count();
        println!(
            "Node {} seat {} {:?}, {observed}/{} hands with opponent reach",
            d.node,
            d.actor,
            d.actions,
            d.hands.len()
        );
        for h in d.hands.iter().take(2) {
            let [a, b] = combo_cards(h.combo as usize).map(card_name);
            let label = if h.coverage.counterfactual == 0 {
                "fallback"
            } else {
                "mix"
            };
            println!("{a}{b} {label} {:.7?} {:?}", h.strategy, h.coverage);
        }
    }
    Ok(())
}
