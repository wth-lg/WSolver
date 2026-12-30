//! A replay of the Mac drill and matched comparisons for six new problems.
use super::{
    Action::*, Linear, Plan, RULES, SEATS, STOP, columns, hand, measure, parse_card, prepare, run,
};
use chop_solver::cards::card_name;
use std::sync::Arc;
use wsolver::table::sampled::six::flop::{Flop, Practice};

fn label(board: &[u8]) -> String {
    board
        .iter()
        .copied()
        .map(card_name)
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn journey(threads: usize, deal: u32) -> Result<(), String> {
    let x = Arc::new(run(&prepare("squeeze", threads)?, threads, Linear, 42)?);
    let mut p = x.practice(deal, Some(hand()?), &STOP)?.ok_or("Stopped.")?;
    p.play_to_river(true)?;
    println!("Deal {deal}, BB with Kc Qd. Check and call. Half pot per street, no raises or rake.");
    loop {
        println!(
            "{:?} {}. Pot {:.1} bb.",
            p.node().street(),
            label(p.board()),
            p.node().committed().iter().sum::<u32>() as f64 / 2.
        );
        while let Some(seat) = p.node().actor() {
            let action = if seat == p.hero() {
                let a = if p.node().choices().any(|(a, _)| a == Check) {
                    Check
                } else {
                    Call
                };
                p.choose(a)?;
                a
            } else {
                p.reply()?
            };
            match action {
                RaiseTo(n) => println!("{} bets {:.1} bb", SEATS[seat], n as f64 / 2.),
                a => println!("{} {a:?}", SEATS[seat]),
            }
        }
        if !p.waiting() {
            break;
        }
        p = p.next_street(50, &STOP)?.ok_or("Stopped.")?;
    }
    let net = p.payments().ok_or("Unfinished betting.")?;
    for (s, v) in net.iter().enumerate() {
        let cards = p.cards(s).map_or_else(|| "hidden".into(), |c| label(&c));
        println!("{:>3} {cards}   net {:+.1} bb", SEATS[s], *v as f64 / 2.);
    }
    review(&p)
}

fn review(p: &Practice) -> Result<(), String> {
    println!(
        "Chosen minus alternative in bb. Each street assumes no later bets. Do not add the gaps."
    );
    for (x, line) in p.review() {
        let mut n = x.plan().tree().root();
        for &(s, a) in line {
            if s == p.hero() {
                let i = n.choices().position(|(v, _)| a == v).unwrap();
                let checks = x
                    .price_twice(n.index(), hand()?, &STOP)?
                    .ok_or("Stopped.")?;
                for (j, c) in checks.into_iter().enumerate() {
                    print!("{:?} {a:?} sample {}", n.street(), j + 1);
                    if let Some(v) = c.total.conditional {
                        let d = v.difference(i, 1 - i).unwrap();
                        let se = d
                            .standard_error
                            .map_or_else(|| "unknown".into(), |z| format!("{:.3}", z / 2.));
                        println!(
                            "   gap {:+.3}   SE {se}   {:.0} effective   {:.2}% supported",
                            d.ticks / 2.,
                            v.effective_samples,
                            100. * v.supported_share
                        );
                    } else {
                        println!("   no support");
                    }
                }
            }
            n = n.play(s, a)?;
        }
    }
    Ok(())
}

fn half(f: Flop) -> Result<Arc<Plan>, String> {
    Ok(Arc::new(f.plan(&[f.bet_percent(50)?], &[])?))
}

// Freeze all earlier policies before varying the method on this board.
fn reached(mode: &str, threads: usize) -> Result<[Arc<Plan>; 2], String> {
    let flop = run(&prepare(mode, threads)?, threads, Linear, 42)?;
    let all_check = [4, 5, 0, 1, 2, 3].map(|s| (s, Check));
    let (a, b, turn, river) = match mode {
        "squeeze" => (
            vec![(5, Check), (3, RaiseTo(23)), (5, Call)],
            vec![(5, Check), (3, RaiseTo(46)), (5, Call)],
            "4s",
            "7c",
        ),
        "call" => (
            vec![(5, Check), (2, Check), (3, Check)],
            vec![(5, RaiseTo(8)), (2, Call), (3, Call)],
            "Ad",
            "7s",
        ),
        _ => (all_check.to_vec(), all_check.to_vec(), "9h", "Th"),
    };
    let t = half(flop.advance(&a, parse_card(turn)?)?)?;
    let x = run(&t, threads, Linear, 42)?;
    let r = half(x.advance(&b, parse_card(river)?)?)?;
    Ok([t, r])
}

pub(super) fn study(threads: usize, seeds: u64) -> Result<(), String> {
    eprintln!(
        "Earlier streets fixed at seed 42, Linear after preflop. Gains and paired errors in bb on held-out deals. No later bets."
    );
    print!("street,board,pot_bb,kq_prior,");
    columns();
    for mode in ["squeeze", "call", "limps"] {
        for p in reached(mode, threads)? {
            let f = p.start();
            let prior = f.prior(f.first(), hand()?).ok_or("Missing Kc Qd.")?;
            let board = label(f.community());
            for seed in 30310..30310 + seeds {
                for rule in RULES {
                    print!(
                        "{:?},{board},{:.1},{},",
                        f.street(),
                        f.pot() as f64 / 2.,
                        prior.likelihood
                    );
                    measure(mode, &p, threads, seed, rule)?;
                }
            }
        }
    }
    Ok(())
}
