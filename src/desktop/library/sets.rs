use super::*;

// Keep the pot fixed so players can compare prices across these lessons.
fn spot(board: &str, oop: &str, ip: &str, stack: &str, bets: &str) -> Setup {
    Setup {
        board: board.into(),
        oop: oop.into(),
        ip: ip.into(),
        pot: "12".into(),
        stack: stack.into(),
        bets: bets.into(),
        target: "0.05".into(),
        ..Setup::default()
    }
}

pub(super) static RIVER: [&Lesson; 4] = [
    &Lesson {
        opening: None,
        title: "Price a small bet",
        focus: "Facing 3 bb, compare calling with sevens and ace-jack. Which beats ace-ten?",
        line: &["bet:3"],
        level: "Starter",
        color: MINT,
        spot: || spot("Ac 9d 5s 3c 8h", "9c9s,AdTd,KcQc", "AhJd,7d7h", "36", "25"),
    },
    &Lesson {
        opening: None,
        title: "Face an overbet",
        focus: "They bet 18 bb into 12. Do three fives and king-jack beat the same hands?",
        line: &["bet:18"],
        level: "Starter",
        color: GOLD,
        spot: || spot("Jh 8d 5s 3c 2h", "8c8s,Tc9c:0.25", "KhJs,5h5d", "36", "150"),
    },
    &Lesson {
        opening: None,
        title: "Size a full house",
        focus: "Pick TT for a full house. Compare bets of 3 and 12 bb, then try ace-queen.",
        line: &[],
        level: "Intermediate",
        color: BLUE,
        spot: || {
            spot(
                "Qd Tc 6h 6s 2d",
                "AcQh,TsTh,AsKd",
                "KhQs,QcJd,9s9c,4s4c,6c5c",
                "36",
                "25, 100",
            )
        },
    },
    &Lesson {
        opening: None,
        title: "Block a flush",
        focus: "After a check, compare both ace-jack hands. Which rules out an ace-high flush?",
        line: &["check"],
        level: "Challenge",
        color: CORAL,
        spot: || {
            spot(
                "Ks 9s 5s 7d 2c",
                "AsTs,KhQc,KcQh,9d9c",
                "AsJh,AhJd,QsJs",
                "36",
                "100",
            )
        },
    },
];

pub(super) static DRAWS: [&Lesson; 4] = [
    &Lesson {
        opening: None,
        title: "Count outs",
        focus: "Call 6 bb against a pair of kings? Count winning rivers for ace-jack and nine-seven.",
        line: &["allin"],
        level: "Starter",
        color: MINT,
        spot: || spot("Ks 8s 5d 2c", "KhQd", "AsJs,9h7h", "6", "50"),
    },
    &Lesson {
        opening: None,
        title: "Draw two ways",
        focus: "Face a shove with queen-jack. Which suit adds a flush draw to your straight draw?",
        line: &["allin"],
        level: "Starter",
        color: GOLD,
        spot: || spot("Th 9h 3c", "9c9d", "QhJh,QsJs", "12", "100"),
    },
    &Lesson {
        opening: None,
        title: "Remove a draw",
        focus: "With ace-jack facing 9 bb, which ace rules out the other player’s diamond draw?",
        line: &["bet:9"],
        level: "Intermediate",
        color: BLUE,
        spot: || spot("Jd 8d 4c 2s", "AdKd,JsJh,9sTs", "AdJc,AhJc", "36", "75"),
    },
    &Lesson {
        opening: None,
        title: "A key heart",
        focus: "Call 5.5 bb with jack-ten? See how the ten of hearts changes your winning rivers.",
        line: &["allin"],
        level: "Challenge",
        color: CORAL,
        spot: || spot("9h 8h 2d 3s", "AhKh", "JsTc,JcTh", "5.5", "50"),
    },
];
