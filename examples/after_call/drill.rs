//! Replay the five questions in the desktop drill with the same samples.
use super::{
    Action::{self, *},
    Linear, SEATS, STOP, combo_index, prepare, run,
};
use chop_solver::cards::card_name;
use std::{io, sync::Arc};
use wsolver::table::sampled::six::flop::{Assessment, PriceSource};

fn read_move() -> Result<Action, String> {
    loop {
        let mut s = String::new();
        if io::stdin().read_line(&mut s).map_err(|e| e.to_string())? == 0 {
            return Err("No choice received.".into());
        }
        match s.trim() {
            "1" => return Ok(Fold),
            "2" => return Ok(Call),
            _ => println!("Enter 1 to fold or 2 to call."),
        }
    }
}

fn explain(a: &Assessment) {
    println!(
        "{:?} against {:?}   {} training deals",
        a.chosen, a.other, a.training
    );
    for (i, s) in a.sets.iter().enumerate() {
        let n = i + 1;
        let Some(v) = s else {
            println!("Sample {n} has no price.");
            continue;
        };
        let se = v
            .standard_error
            .map_or_else(|| "unknown".to_owned(), |x| format!("{:.3}", x / 2.));
        let fallback = if v.fallback { "   Used fallback" } else { "" };
        println!(
            "Sample {n}   Chosen {:+.3}   Other {:+.3}   Gap {:+.3}   Paired SE {se}   {:.0} effective{fallback}",
            v.chosen / 2.,
            v.other / 2.,
            v.gap / 2.,
            v.effective
        );
    }
    if let (Some(cost), Some(pct)) = (a.loss_ticks(), a.loss_percent_of_pot()) {
        println!(
            "{:?}   Estimated cost {:.2} bb   {pct:.1}% of pot",
            a.grade(),
            cost / 2.
        );
    } else {
        println!("No grade   {:?}", a.grade());
    }
}

pub(super) fn play(threads: usize, cutoff: bool, answers: Option<&str>) -> Result<(), String> {
    if answers.is_some_and(|s| s.len() != 5 || !s.bytes().all(|b| matches!(b, b'1' | b'2'))) {
        return Err("Choose five moves using 1 for fold or 2 for call.".into());
    }
    let (mode, line, history) = if cutoff {
        (
            "limps",
            vec![
                (4, Check),
                (5, Check),
                (0, Check),
                (1, Check),
                (2, Check),
                (3, RaiseTo(6)),
                (4, Call),
                (5, Call),
                (0, Call),
                (1, Call),
            ],
            "Five checks. The button bets and four players call.",
        )
    } else {
        (
            "squeeze",
            vec![(5, Check), (3, RaiseTo(23))],
            "The big blind checks and the button bets.",
        )
    };
    let study = Arc::new(run(&prepare(mode, threads)?, threads, Linear, 42)?);
    let node = study.plan().tree().replay(&line)?;
    let seat = node.actor().ok_or("No decision.")?;
    let price = node.bets().iter().max().unwrap() - node.bets()[seat];
    let pot = node.committed().iter().sum::<u32>();
    println!(
        "Qs 8h 3c   {}   {history}   Pot {:.1} bb   Call {:.1} bb",
        SEATS[seat],
        pot as f64 / 2.,
        price as f64 / 2.
    );
    println!(
        "Linear CFR. No raises or rake. Later streets check through. Net includes chips paid before this choice."
    );
    let mut loss = 0.;
    let mut graded = 0;
    for i in 0..5 {
        let mut hand = study
            .practice_at(&line, i, None, &STOP)?
            .ok_or("Stopped.")?;
        let [a, b] = hand.cards(seat).ok_or("No private cards.")?;
        println!(
            "\nHand {} of 5   {} {}   1 Fold   2 Call",
            i + 1,
            card_name(a),
            card_name(b)
        );
        let choice = match answers {
            Some(moves) => {
                if moves.as_bytes()[i as usize] == b'1' {
                    Fold
                } else {
                    Call
                }
            }
            None => read_move()?,
        };
        let id = combo_index(a, b) as u16;
        let assessment = study
            .assess(node.index(), id, choice, PriceSource::Line, &STOP)?
            .ok_or("Stopped.")?;
        explain(&assessment);
        if let Some(cost) = assessment.loss_ticks() {
            loss += cost / 2.;
            graded += 1;
        }
        hand.choose(choice)?;
        let net = hand.payments().ok_or("Hand still active.")?[seat];
        println!("On this deal alone   Net {:+.1} bb", net as f64 / 2.);
    }
    if graded == 0 {
        println!("\n0 graded   No reliable cost yet");
    } else {
        println!(
            "\n{graded} graded   {:.2} bb per graded choice",
            loss / f64::from(graded)
        );
    }
    Ok(())
}
