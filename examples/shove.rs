//! Run with `cargo run --release --locked --example shove`.
use std::sync::atomic::AtomicBool;
use wsolver::icm::shove::{Hand, Limits, Report, Spot, Utility, solve};

fn frequency(hands: &[Hand]) -> f64 {
    let reach = hands.iter().map(|h| h.reach).sum::<f64>();
    hands.iter().map(|h| h.frequency * h.reach).sum::<f64>() / reach
}

fn study(spot: Spot<'_>, limits: Limits) -> Result<Report, String> {
    let r = solve(spot, limits, &AtomicBool::new(false))?;
    println!(
        "\n{:?}  stacks {:?}  {:?}",
        spot.ranges, spot.stacks, spot.utility
    );
    println!(
        "shove {:.3}%  call given shove {:.3}%  {:?} EV changes {:.7?}",
        frequency(&r.shove) * 100.,
        frequency(&r.call) * 100.,
        r.units,
        r.ev
    );
    if r.shove.len() == 1 && r.call.len() == 1 {
        println!(
            "fold vs shove {:.5?}  fold vs call {:.5?}",
            r.shove[0].ev.unwrap(),
            r.call[0].ev.unwrap()
        );
    }
    let status = if r.gap <= limits.target {
        "met"
    } else {
        "missed"
    };
    println!(
        "measured gains [{:.3e}, {:.3e}]  max {:.3e}  target {:.3e} {status}  {:?} after {} rounds ({:.3} ms)",
        r.gain[0],
        r.gain[1],
        r.gap,
        limits.target,
        r.stop,
        r.iterations,
        r.elapsed.as_secs_f64() * 1000.
    );
    Ok(r)
}

fn main() -> Result<(), String> {
    println!("Shove or fold, then call or fold. Starting stacks include posts of 0.5 and 1.");
    println!(
        "Any third seat is idle. ICM can be general-sum, so gains measure unilateral deviations only."
    );
    let spot = Spot {
        stacks: &[8., 6., 6.],
        active: [0, 1],
        posts: [0.5, 1.],
        ranges: ["QdQh", "AcKc"],
        utility: Utility::Chips,
    };
    let limits = Limits {
        iterations: 256,
        target: 1e-6,
        ..Limits::default()
    };
    let chips = study(spot, limits)?;
    let bubble = Spot {
        utility: Utility::Icm(&[60., 40.]),
        ..spot
    };
    let prize = study(bubble, limits)?;
    assert!(chips.call[0].frequency > 0.99 && prize.call[0].frequency < 0.01);

    // Removing the idle stack leaves chip EV unchanged.
    let heads_up = Spot {
        stacks: &[8., 6.],
        ..bubble
    };
    let factor = (60. - 40.) / (8. + 6.);
    let linear = study(
        heads_up,
        Limits {
            target: limits.target * factor,
            ..limits
        },
    )?;
    for i in 0..2 {
        assert!((linear.ev[i] - chips.ev[i] * factor).abs() < 1e-12);
        assert!((linear.gain[i] - chips.gain[i] * factor).abs() < 1e-12);
    }
    assert_eq!(linear.shove[0].frequency, chips.shove[0].frequency);
    assert_eq!(linear.call[0].frequency, chips.call[0].frequency);
    println!("Heads-up prize changes matched chips times {factor:.6}.");

    println!("\nAcKc and AsKs tie on 1,467,192 of 1,712,304 boards.");
    study(
        Spot {
            ranges: ["AcKc", "AsKs"],
            stacks: &[10.; 3],
            ..bubble
        },
        limits,
    )?;
    let all = "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+";
    println!("\nAll 1,326 combos per seat, capped at 128 rounds.");
    let full = study(
        Spot {
            ranges: [all; 2],
            ..bubble
        },
        Limits {
            iterations: 128,
            ..limits
        },
    )?;
    assert_eq!([full.shove.len(), full.call.len()], [1326; 2]);
    Ok(())
}
