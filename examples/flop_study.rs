//! Run `cargo run --release --locked --example flop_study`.
//! Compare a shove and the response on the same small set of physical flops.

use chop_solver::cards::{card_name, parse_board};
use std::time::Instant;
use wsolver::{
    Spot,
    reports::flops::strategy::{Status, Strategy, compare},
};

fn main() -> Result<(), String> {
    let mut spot: Spot = wsolver::from_json(include_bytes!("flop.json"))?;
    spot.oop_range = "AsAd,KhKc:0.5".into();
    spot.ip_range = "AsAh,TsTd:0.5".into();
    let boards = ["2c3d4h", "2c9sTh", "2c3cAs", "4c6sTs", "2cKhAs"]
        .map(|s| parse_board(s).unwrap().try_into().unwrap());
    println!(
        "OOP {} vs IP {} · pot {} · stack {} chips",
        spot.oop_range, spot.ip_range, spot.pot, spot.stack
    );
    println!("Only the selected flops count. Rare shoves give their responses less weight.");
    for (name, line) in [
        ("Flop start", &[][..]),
        ("Facing the shove", &["allin"][..]),
    ] {
        let start = Instant::now();
        let report = compare(&spot, &boards, line, 10., |_| true)?;
        println!(
            "\n{name} · {} acts · target {}% pot · {:.1?}",
            ["OOP", "IP"][report.player],
            spot.target_exploitability,
            start.elapsed()
        );
        let print_strategy = |s: &Strategy| {
            for ((key, _), p) in report.actions.iter().zip(&s.frequencies) {
                print!("  {key} {:.3}%", 100. * p);
            }
            println!("  EV {:+.4} chips", s.ev);
        };
        for row in &report.rows {
            print!(
                "{}  {:?} {:?}  chance {:.7}%",
                row.flop.cards.map(card_name).concat(),
                row.flop.pairing,
                row.flop.suits,
                100. * row.flop.probability
            );
            if let Some(p) = row.line_probability {
                print!("  line {:.4}%", 100. * p);
            }
            if let Some(m) = &row.measurement {
                print!("  {:?}  gap {:.5}% pot", m.stopped, m.gap_pct);
            }
            match &row.status {
                Status::Complete(s) => print_strategy(s),
                status => println!("  {status:?}"),
            }
        }
        println!(
            "Share of all deals · selected {:.7}% · covered {:.7}% · covered and reached {:.7}%",
            100. * report.selected_mass,
            100. * report.covered_mass,
            100. * report.reached_mass
        );
        if let Some(mean) = &report.mean {
            print!("At this decision on covered flops");
            print_strategy(mean);
        }
    }
    Ok(())
}
