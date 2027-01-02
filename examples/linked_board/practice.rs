//! Run a mixed exercise on the demo or a saved flop decision.
//! Menu numbers, decision numbers and set numbers start at one.

use super::{AtomicBool, RaiseTo, card_name, example, io, read};
use chop_solver::{cards::Card, equity::combo_cards};
use std::{io::Write, sync::atomic::Ordering};
use wsolver::table::{
    external::{
        Signal,
        board::{FlopDrill, Question},
    },
    streets::Node,
};

const USAGE: &str = "Use practice [set [decision [FILE]]]. Numbers start at 1. Use a file path so you can enter answers on stdin.";

fn choose(max: usize) -> Result<Option<usize>, String> {
    loop {
        print!("Your choice (1–{max}, q to leave)  ");
        io::stdout().flush().map_err(|e| e.to_string())?;
        let mut line = String::new();
        if io::stdin()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
            || line.trim().eq_ignore_ascii_case("q")
        {
            return Ok(None);
        }
        if let Ok(i) = line.trim().parse::<usize>()
            && (1..=max).contains(&i)
        {
            return Ok(Some(i - 1));
        }
        println!("Choose a listed number.");
    }
}

fn menu(node: Node<'_>, bb: f64) -> Vec<String> {
    let s = node.actor().unwrap();
    node.choices()
        .map(|(a, child)| {
            let add = f64::from(child.committed()[s] - node.committed()[s]) / bb;
            match a {
                RaiseTo(_) if node.bets().iter().all(|&n| n == 0) => format!("Bet {add:.2} bb"),
                RaiseTo(to) => format!("Raise to {:.2} bb (add {add:.2})", f64::from(to) / bb),
                super::Call => format!("Call {add:.2} bb"),
                _ => format!("{a:?}"),
            }
        })
        .collect()
}

fn ask(
    i: usize,
    flop: [Card; 3],
    q: &Question,
    actions: &[String],
    bb: f64,
) -> Result<Option<Signal>, String> {
    let board = flop.map(card_name).concat();
    let hand = combo_cards(q.hand).map(card_name).concat();
    println!("\nHand {} of 5   Flop {board}   Your cards {hand}", i + 1);
    for (j, label) in actions.iter().enumerate() {
        println!("  {}  {label}", j + 1);
    }
    let Some(m) = choose(actions.len())? else {
        return Ok(None);
    };
    let Ok(a) = q.assess(m) else {
        println!("Ungraded. This hand did not have support in both checks.");
        return Ok(Some(Signal::Limited));
    };
    if q.complete() {
        let gap = a.gaps[0].ticks / bb;
        let grade = if gap.abs() <= 0.01 {
            Signal::Close
        } else {
            a.signal
        };
        println!(
            "{grade:?}   {} minus {}  {gap:+.4} bb   Full price",
            actions[m], actions[a.other]
        );
        return Ok(Some(grade));
    }
    println!("{:?}   {} minus {}", a.signal, actions[m], actions[a.other]);
    for gap in a.gaps {
        let error = gap
            .error
            .map_or_else(|| "unavailable".into(), |e| format!("{:.4}", e / bb));
        println!("  {:+.4} bb   SE {error}", gap.ticks / bb);
    }
    Ok(Some(a.signal))
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let index = |i| -> Result<u32, String> {
        args.get(i).map_or(Ok(0), |s: &String| {
            s.parse::<u32>()
                .ok()
                .and_then(|x| x.checked_sub(1))
                .ok_or_else(|| USAGE.into())
        })
    };
    let set = index(0)?;
    let pos = index(1)? as usize;
    let study = match args {
        [_, _, file] if file != "-" => read(file)?,
        [..] if args.len() <= 2 => example()?,
        _ => return Err(USAGE.into()),
    };
    study.validate()?;
    let round = &study.rounds[0];
    let s = &study.preflop;
    let moves = round
        .moves
        .get(..pos)
        .ok_or("No such decision on this flop.")?;
    let stop = AtomicBool::new(false);
    let pre = s
        .schedule
        .solve(&s.game, &s.line, &stop, |_, _| {})?
        .ok_or("Preflop stopped.")?;
    let b = pre.reply.to_flop(&[study.close])?.flop(
        study.board[..3].try_into().unwrap(),
        round.levels.clone(),
        20000,
    )?;
    let mut node = b.tree().root();
    for &a in moves {
        node = node.play(node.actor().ok_or("Flop complete.")?, a)?;
    }
    let seat = node
        .actor()
        .ok_or("Flop complete. Choose an earlier decision.")?;
    let bb = f64::from(s.game.big_blind);
    let pot = node.committed().iter().map(|&c| f64::from(c)).sum::<f64>() / bb;
    let actions = menu(node, bb);
    let config = round.config;
    let draws = (config.batches * 4).clamp(1024, 8192);
    let job = FlopDrill {
        set,
        index: node.index(),
        config,
        draws,
    };
    println!(
        "Set {}   Decision {}   Seat {}   Pot {pot:.2} bb",
        set + 1,
        pos + 1,
        seat + 1
    );
    println!("Boards follow preflop play. Repeat the same flop moves. No later bets or rake.");
    if s.game.stacks.len() == 2 {
        println!(
            "Prices cover all legal hands and finishes at the trained strategies. Gaps within 0.01 bb are ungraded."
        );
    } else {
        println!(
            "Two checks of {draws} deals. Close and Limited are ungraded. SE covers sampling error."
        );
    }
    let mut counts = [0; 3];
    let mut error = None;
    let result = job.stream(
        &b,
        &stop,
        |_, _| {},
        |i, flop, q| match ask(i, flop, q, &actions, bb) {
            Ok(Some(signal)) => {
                counts[match signal {
                    Signal::Ahead => 0,
                    Signal::Behind => 1,
                    _ => 2,
                }] += 1
            }
            Ok(None) => stop.store(true, Ordering::Relaxed),
            Err(e) => {
                error = Some(e);
                stop.store(true, Ordering::Relaxed);
            }
        },
    )?;
    if let Some(e) = error {
        return Err(e);
    }
    if result.is_some() {
        let [a, b, c] = counts;
        println!("{a} ahead   {b} behind   {c} ungraded");
    } else {
        println!("Stopped before completing the set.");
    }
    Ok(())
}
