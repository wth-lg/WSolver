//! Run `cargo run --release --locked --example river_values`.
//! Times checked, single-seat updates on a warm plan, excluding the pairwise check.

use chop_solver::{cards::parse_board, eval::evaluate};
use std::{cmp::Ordering, hint::black_box, time::Instant};
use wsolver::equity::river::{Mass, Plan, Terminal};

const BOARD: &str = "2c3d4h8sKh";
const FULL: &str = "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+";
const N: usize = 1081;

fn measure(name: &str, reach: &[f32], mut update: impl FnMut(usize, &[f32])) {
    const BATCH: usize = 512;
    let mut samples = [0.; 11];
    for sample in &mut samples {
        let start = Instant::now();
        for i in 0..BATCH {
            update(i % 2, &reach[i..i + N]);
        }
        *sample = start.elapsed().as_secs_f64() * 1e6 / BATCH as f64;
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{name}: {:.3} us/update (range {:.3}..{:.3}, median of {} x {BATCH})",
        samples[5],
        samples[0],
        samples[10],
        samples.len()
    );
}

fn main() -> Result<(), String> {
    let plan = Plan::new(BOARD, [FULL; 2])?;
    let [hands, opponents] = plan.combos();
    assert_eq!(hands, opponents);
    assert_eq!(hands.len(), N);
    let reach: Vec<_> = (0..2 * N)
        .map(|i| ((i * 317 + 41) % 997) as f32 / 997.)
        .collect();
    let mut mass = vec![Mass::default(); N];
    let mut chips = vec![0.; N];
    let showdown = Terminal {
        deduction: 2.3,
        ..Terminal::new(100., [10., 20.])
    };
    let fold = Terminal {
        folder: Some(0),
        ..showdown
    };
    println!(
        "{N} hands per seat, {} plan heap bytes, {} bytes per reach + chip output, {} bytes per mass output",
        plan.heap_bytes(),
        N * (size_of::<f32>() + size_of::<f64>()),
        size_of_val(&mass[..])
    );

    let board = parse_board(BOARD)?;
    let rank: Vec<_> = hands
        .iter()
        .map(|h| evaluate(&[&board[..], &h.cards].concat()))
        .collect();
    let mut singleton = vec![0.; N];
    singleton[0] = 1.;
    let mut zero = 0;
    let mut error = 0_f64;
    for hero in 0..2 {
        for weights in [&reach[hero..hero + N], &singleton[..]] {
            plan.masses(hero, weights, &mut mass)?;
            plan.values(hero, weights, showdown, &mut chips)?;
            for (i, hand) in hands.iter().enumerate() {
                let mut want = Mass::default();
                let mut value = 0.;
                for (j, other) in opponents.iter().enumerate() {
                    if hand.overlaps(other) {
                        continue;
                    }
                    let (bucket, share) = match rank[i].cmp(&rank[j]) {
                        Ordering::Greater => (&mut want.win, 1.),
                        Ordering::Equal => (&mut want.tie, 0.5),
                        Ordering::Less => (&mut want.loss, 0.),
                    };
                    let w = f64::from(weights[j]);
                    *bucket += w;
                    value +=
                        w * (share * (130. - f64::from(showdown.deduction)) - [10., 20.][hero]);
                }
                assert_eq!(mass[i], want);
                error = error.max((value - chips[i]).abs());
                if want == Mass::default() {
                    assert_eq!(chips[i], 0.);
                    zero += 1;
                }
            }
        }
    }
    assert_eq!(zero, 2 * (N - 45 * 44 / 2));
    assert!(error < 1e-8);
    println!(
        "Pairwise check: max absolute W/T/L error 0, chip error {error:.3e}, {zero} blocked zero rows"
    );

    measure("W/T/L", &reach, |hero, r| {
        plan.masses(hero, r, &mut mass).unwrap();
        black_box(&mass[..]);
    });
    for (name, t) in [("showdown", showdown), ("fold", fold)] {
        measure(name, &reach, |hero, r| {
            plan.values(hero, r, t, &mut chips).unwrap();
            black_box(&chips[..]);
        });
    }
    Ok(())
}
