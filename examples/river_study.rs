//! Run `cargo run --release --locked --example river_study`.
//! Times include final reports and exclude trainer construction. These are local samples.

use chop_solver::{cards::parse_board, range::parse_range};
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    DEMO, Solution, Spot, from_json,
    river::{Outcome, Schedule, Trainer},
    solve,
};

// Average the native root reports over legal deals, including card removal.
fn root(spot: &Spot, s: &Solution) -> Result<([f64; 2], Vec<f64>), String> {
    let board = parse_board(&spot.board)?;
    let oop = parse_range(&spot.oop_range, &board)?;
    let ip = parse_range(&spot.ip_range, &board)?;
    let rows = s.root_values.as_ref().unwrap();
    let mut ev = [0.; 2];
    let mut mix = vec![0.; s.nodes[0].actions.len()];
    let mut total = 0.;
    for (i, a) in oop.iter().enumerate() {
        for (j, b) in ip.iter().enumerate().filter(|(_, b)| !a.overlaps(b)) {
            let weight = f64::from(a.weight) * f64::from(b.weight);
            total += weight;
            ev[0] += weight * f64::from(rows[0][i].ev.unwrap());
            ev[1] += weight * f64::from(rows[1][j].ev.unwrap());
            for (freq, &p) in mix.iter_mut().zip(&s.nodes[0].combos[i].strategy) {
                *freq += weight * f64::from(p);
            }
        }
    }
    for x in ev.iter_mut().chain(&mut mix) {
        *x /= total;
    }
    Ok((ev, mix))
}

fn compare(spot: Spot) -> Result<(), String> {
    let mut trainer = Trainer::new(spot)?;
    let native = solve(trainer.tree().spot().clone())?;
    let (ev, mix) = root(trainer.tree().spot(), &native)?;
    println!(
        "{} decisions, root {:?}, {} OOP and {} IP hands",
        native.nodes.len(),
        native.nodes[0].actions,
        native.nodes[0].combos.len(),
        native.nodes[1].combos.len()
    );
    println!(
        "Existing engine: {} rounds, EV {ev:.6?}, gap {:.6}%, mix {mix:.5?}",
        native.iterations, native.exploitability_pct
    );
    let stop = AtomicBool::new(false);
    for schedule in [Schedule::Stock, Schedule::Hs15] {
        let Outcome::Finished {
            solution: s,
            progress: p,
            ..
        } = trainer.run(schedule, &stop, |_| {})?
        else {
            unreachable!()
        };
        assert_eq!(s.nodes.len(), native.nodes.len());
        for (a, b) in s.nodes.iter().zip(&native.nodes) {
            assert_eq!(a.line, b.line);
            assert_eq!(a.player, b.player);
            assert_eq!(a.actions, b.actions);
        }
        let (check, mix) = root(trainer.tree().spot(), &s)?;
        assert!((p.ev[0] + p.ev[1] - f64::from(trainer.tree().spot().pot)).abs() < 1e-4);
        for (i, v) in check.iter().enumerate() {
            assert!((v - p.ev[i]).abs() < 1e-5);
            assert!((p.best_response_ev[i] - p.ev[i] - p.gain[i]).abs() < 1e-5);
        }
        println!(
            "{schedule:?}: {:?} at {} rounds, EV {:.6?}, gains [{:.3e}, {:.3e}], gap {:.6e}%, mix {mix:.5?}, {:.3} ms",
            s.stopped,
            p.iterations,
            p.ev,
            p.gain[0],
            p.gain[1],
            p.exploitability_pct,
            s.seconds * 1000.
        );
        if trainer.tree().spot().raise_cap == 0 {
            let response = trainer.tree().decision(&["bet:10"])?;
            let call = s.nodes[response.index].combos[0].strategy[1];
            let bluff = s.nodes[0]
                .combos
                .iter()
                .find(|c| c.cards.contains('3'))
                .unwrap()
                .strategy[1];
            println!("Bluff {bluff:.5}, call {call:.5}");
            assert!(
                (p.ev[0] - 7.5).abs() < 0.01
                    && (bluff - 0.5).abs() < 0.02
                    && (call - 0.5).abs() < 0.02
            );
        } else {
            assert_eq!(s.iterations, native.iterations);
        }
    }
    if trainer.tree().spot().raise_cap == 2 {
        let Outcome::Cancelled(p) = trainer.run(Schedule::Stock, &stop, |_| {
            stop.store(true, Ordering::Relaxed)
        })?
        else {
            unreachable!()
        };
        println!(
            "Cancelled after {} rounds with measured gap {:.6}%",
            p.iterations, p.exploitability_pct
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut spot: Spot = from_json(DEMO.as_bytes())?;
    spot.threads = 1;
    spot.root_values = true;
    let mut check = spot.river.clone();
    check.bet.clear();
    spot.river_ip = Some(check);
    println!("Equal value and air, pot bet only. Expected EV [7.5, 2.5], bluff and call each 0.5.");
    compare(spot.clone())?;

    spot.oop_range = "TT+,77,44,22,AK,KQ,QJ,J9s:0.5,98s,AQ,ATs,65s".into();
    spot.ip_range = "99+,77,44,AK,KJ+,QT+,JT,AT+,A7s:0.3,98,86s".into();
    spot.lines.clear();
    spot.river_ip = None;
    spot.river.bet.clear();
    spot.river.bet_chips = vec![3.125];
    spot.river.raise_x = vec![2.5];
    spot.river.allin = true;
    spot.max_iterations = 250;
    spot.target_exploitability = 0.;
    for cap in [1, 2] {
        spot.raise_cap = cap;
        println!("\nRaise cap {cap}, 2.5x raises and shoves");
        compare(spot.clone())?;
    }
    Ok(())
}
