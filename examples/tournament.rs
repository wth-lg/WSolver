//! Run `cargo run --release --locked --example tournament` for a three-seat bubble.
//! Supply comma-separated stacks and payouts, then two optional one-based seats.
//!
//! ```text
//! cargo run --release --locked --example tournament -- 50,30,20 60,40 1 2
//! cargo run --release --locked --example tournament -- 70,30 100
//! ```
//!
//! The comparison transfers the smaller stack with no dead chips or ties.
//! Prize amounts use the input payout units. Finish percentages start at first place.

use wsolver::icm;

fn amounts(list: &str) -> Result<Vec<f64>, String> {
    list.split(',')
        .map(|s| {
            s.trim()
                .parse()
                .map_err(|_| format!("invalid amount {s:?}"))
        })
        .collect()
}

fn seat(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .ok()
        .and_then(|i| i.checked_sub(1))
        .ok_or_else(|| "seat numbers start at 1".into())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (stacks, payouts, hero, opponent) = match args.as_slice() {
        [] => (vec![100.; 3], vec![60., 40., 0.], 0, 1),
        [s, p] => (amounts(s)?, amounts(p)?, 0, 1),
        [s, p, h, v] => (amounts(s)?, amounts(p)?, seat(h)?, seat(v)?),
        _ => return Err("usage: tournament STACKS PAYOUTS [HERO OPPONENT]".into()),
    };
    let tournament = icm::calculate(&stacks, &payouts)?;
    let risk = tournament.all_in(hero, opponent)?;
    println!("Payouts {payouts:?}");
    for (i, player) in tournament.players().iter().enumerate() {
        print!(
            "Seat {}  {} chips  expected prize {:.6}  finish",
            i + 1,
            player.stack,
            player.expected_prize
        );
        for p in &player.finish {
            print!("  {:.4}%", p * 100.);
        }
        println!();
    }
    println!(
        "Seat {} vs {} for {} chips",
        hero + 1,
        opponent + 1,
        risk.effective_stack
    );
    println!(
        "Prize before {:.6}  after win {:.6} (gain {:.6})  after loss {:.6} (loss {:.6})",
        risk.before, risk.after_win, risk.gain, risk.after_loss, risk.loss
    );
    if let Some(t) = risk.threshold {
        println!(
            "Bubble factor {:.6}  break-even win rate {:.6}%",
            t.bubble_factor,
            t.break_even * 100.
        );
        if tournament.winner_take_all() {
            println!(
                "Winner takes all. Equivalent chip EV changes are +{0} and -{0} chips.",
                risk.effective_stack
            );
        } else {
            println!("Risk premium {:+.6} percentage points", t.risk_premium_pp());
        }
    } else {
        println!(
            "Flat payouts. Every win rate yields the same prize. Bubble factor and break-even are undefined."
        );
    }
    Ok(())
}
