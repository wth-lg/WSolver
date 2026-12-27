//! Run `cargo run --release --locked --example flops -- 8` for eight workers.
//! Times one catalog (including parsing and pool setup) and one grouping per spot.

use chop_solver::cards::{card_name, parse_board};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::reports::flops::{Pairing, Suits, calculate};

const FULL: &str = "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+";
const SHARED: [&str; 2] = ["AsAd,KhKc:0.5", "AsAh,TsTd:0.5"];

fn main() -> Result<(), String> {
    let threads = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "1".into())
        .parse()
        .map_err(|_| "Expected a worker count.")?;
    let cancel = AtomicBool::new(false);
    for (label, ranges) in [
        ("All hands", [FULL; 2]),
        (
            "Weighted",
            [
                "55+,A2s+,KTs+,QJs,ATo+:0.5",
                "22-QQ,A2s+,K9s+,QTs+,JTs,ATo+,KQo:0.75",
            ],
        ),
        ("Shared ace", SHARED),
    ] {
        let start = Instant::now();
        let catalog = calculate(ranges, threads, &cancel)?.ok_or("Cancelled")?;
        let elapsed = start.elapsed();
        let all = catalog.select(|_| true);
        let start = Instant::now();
        let groups = all.groups();
        println!(
            "{label} · workers {threads} · catalog {elapsed:.2?} · grouping {:.2?}",
            start.elapsed()
        );
        println!(
            "  {} deals, mass {}, {} flops ({} blocked), {} groups",
            catalog.deals,
            catalog.mass,
            all.boards.len(),
            all.boards.len() - all.conditional().count(),
            groups.len()
        );
        let paired = catalog.select(|f| f.pairing == Pairing::Pair && f.suits == Suits::Rainbow);
        println!(
            "  Rainbow pairs: {} boards, {:.6}% of all flops",
            paired.boards.len(),
            100. * paired.coverage
        );
        if let Some(group) = paired.groups().into_iter().find(|g| g.coverage > 0.) {
            println!(
                "  {} and suit equivalents: {} members, {:.6}% of rainbow pairs",
                group.boards[0].cards.map(card_name).join(" "),
                group.boards.len(),
                100. * group.coverage / paired.coverage
            );
        }
        if let Some((row, p)) = paired.conditional().next() {
            println!(
                "  {} given rainbow pairs: {:.6}%",
                row.cards.map(card_name).join(" "),
                100. * p
            );
        }
        if ranges == SHARED {
            for text in ["2c3c4c", "As2c3c", "AsKh2c"] {
                let mut cards = parse_board(text)?;
                cards.sort_unstable();
                let f = catalog
                    .boards
                    .iter()
                    .find(|f| f.cards == cards.as_slice())
                    .unwrap();
                println!(
                    "  {text}: mass {}, chance {:.8}%",
                    f.mass,
                    100. * f.probability
                );
            }
        }
    }
    Ok(())
}
