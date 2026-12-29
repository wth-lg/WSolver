//! Compare individual hand rules and wider patterns with a solved baseline.
use super::*;
use crate::desktop::model::{Compact, Limits};

fn suited(board: &str) -> Setup {
    Setup {
        board: board.into(),
        oop: "AKs,JJ,87s".into(),
        ip: "AQs,TT,KTs,76s".into(),
        pot: "10".into(),
        stack: "50".into(),
        bets: "50".into(),
        threads: "4".into(),
        limits: Limits {
            compact: Some(Compact::Stock),
            max_memory_mb: 13,
            max_iterations: 500,
            ..Limits::default()
        },
        ..Setup::default()
    }
}

pub(super) static LESSONS: [&Lesson; 4] = [
    &Lesson {
        title: "Bluff with ace-high",
        focus: "In What if? choose Bet 5 only for ace-king of clubs. Solve with lock to see what changes.",
        opening: Some(["Ac", "Kc"]),
        line: &[],
        level: "One hand",
        color: GOLD,
        spot: || suited("Qs 9s 4s"),
    },
    &Lesson {
        title: "Bet every suited AK",
        focus: "In What if? choose Class. Make all four suited ace-kings bet 5. Only the spades have a flush.",
        opening: Some(["As", "Ks"]),
        line: &[],
        level: "Whole class",
        color: MINT,
        spot: || suited("Qs 9s 4s"),
    },
    &Lesson {
        title: "Fold all the tens",
        focus: "These tens have no spade. In What if? try Class and Fold only. What about the tens with a flush?",
        opening: Some(["Tc", "Td"]),
        line: &["bet:5"],
        level: "Facing a bet",
        color: BLUE,
        spot: || suited("Qs 9s 4s 2s"),
    },
    &Lesson {
        title: "Remove a bluff",
        focus: "In What if? make the threes check every time. Solve with lock. Should queens still call a pot bet?",
        opening: Some(["3d", "3s"]),
        line: &[],
        level: "Opponent reply",
        color: CORAL,
        spot: CATCH.spot,
    },
];
