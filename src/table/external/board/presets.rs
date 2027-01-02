//! Reproducible starting points shared by the app and command line.
use super::{Algorithm, BoardStudy, Config, RoundSetup};
use crate::{
    postflop::update::Predictive,
    table::{
        Action::{Call, Check, Fold, RaiseTo},
        Game, Menu,
        external::{Options, Refit, Rule, Schedule, Study},
        streets::{Level, Size},
    },
};
use chop_solver::cards::{parse_board, parse_card};

/// Six players dealt in. Four folded before the flop bet and call.
pub fn four_bet() -> Result<BoardStudy, String> {
    let preflop = Study {
        game: Game {
            stacks: vec![200; 6],
            button: 3,
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: [5, 20, 48, 110]
                .map(|size| Menu {
                    to: vec![size],
                    all_in: false,
                })
                .to_vec(),
            allow_limps: true,
        },
        line: vec![RaiseTo(5), Fold, Fold, Fold, Fold, RaiseTo(20), RaiseTo(48)],
        schedule: Schedule {
            opening: Options {
                batches: 64,
                max_memory_mb: 640,
                ..Options::default()
            },
            refit: Refit::Thin,
            reply_rule: Rule::Linear,
            reply_batches: 256,
        },
    };
    let round = |rule, moves| RoundSetup {
        levels: [Size::Pot(5000), Size::Times(250)]
            .map(|s| Level {
                common: vec![s],
                overrides: vec![],
            })
            .to_vec(),
        config: Config {
            batches: 1024,
            draws: 16,
            threads: 8,
            max_memory_mb: 512,
            rule,
        },
        moves,
    };
    Ok(BoardStudy {
        preflop,
        close: Call,
        board: parse_board("Qs8h3c4sJd")?,
        example: [parse_card("Kc")?, parse_card("Qd")?],
        rounds: vec![
            round(Rule::Linear.into(), vec![Check, RaiseTo(49), Call]),
            round(Rule::Linear.into(), vec![Check, Check]),
            round(Algorithm::Predictive(Predictive::Half), vec![RaiseTo(98)]),
        ],
    })
}

/// Two players dealt in. The button opened and both checked the flop.
pub fn heads_up() -> Result<BoardStudy, String> {
    let mut d = four_bet()?;
    d.preflop.game.stacks = vec![200; 2];
    d.preflop.game.button = 0;
    d.preflop.line = vec![RaiseTo(5)];
    d.rounds[0].moves = vec![Check, Check];
    d.rounds[1].config.rule = Algorithm::Stock;
    d.rounds[2].moves.clear();
    Ok(d)
}

/// Flop and turn in the same order as the numbered turn comparisons.
pub const TURN_BOARDS: [(&str, &str); 17] = [
    ("Qs8h3c", "4s"),
    ("Kc7c2c", "Qh"),
    ("5c5d5h", "Ts"),
    ("AdKdJd", "8c"),
    ("7c8s9s", "Th"),
    ("AcTh5d", "6d"),
    ("Jd8s6c", "2c"),
    ("AsKsQh", "7d"),
    ("TdTs2s", "3d"),
    // First used for the separate 256-round comparison.
    ("8s4d2c", "9h"),
    ("AhJc7h", "2h"),
    ("Ts9d8c", "7s"),
    ("6d6c6h", "6s"),
    ("KcQsJs", "Ac"),
    ("3d4d5d", "2d"),
    ("TcTh9h", "9s"),
    ("Ad8c3h", "As"),
];

/// Set up two players on a new public board. The study hand is a
/// display selection and does not change either player's private range.
pub fn turn_board(
    board: [u8; 4],
    example: [u8; 2],
    large: bool,
    called: bool,
) -> Result<BoardStudy, String> {
    let mut s = if large { four_bet()? } else { heads_up()? };
    s.board = board.to_vec();
    s.example = example;
    s.rounds.truncate(2);
    s.rounds[1].moves.clear();
    s.rounds[0].moves = if called {
        vec![Check, RaiseTo(if large { 49 } else { 5 }), Call]
    } else {
        vec![Check, Check]
    };
    s.validate()?;
    Ok(s)
}

/// One-based case number. Keep the two original lessons first.
pub fn turn_number(index: usize, large: bool, called: bool) -> Result<usize, &'static str> {
    if index >= TURN_BOARDS.len() {
        return Err("Choose a listed turn board.");
    }
    Ok(4 * index + 1 + usize::from(large) + 2 * usize::from(called ^ (large && index == 0)))
}

/// Get the setup, including preflop and flop inputs, for a terminal
/// comparison. Use two free cards if the board blocks the usual example.
pub fn turn_case(number: usize) -> Result<BoardStudy, String> {
    if !(1..=4 * TURN_BOARDS.len()).contains(&number) {
        return Err("Choose a turn case from 1 to 68.".into());
    }
    let order = number - 1;
    let (flop, turn) = TURN_BOARDS[order / 4];
    let board = parse_board(&format!("{flop}{turn}"))?;
    let mut example = [parse_card("Kc")?, parse_card("Qd")?];
    if example.iter().any(|c| board.contains(c)) {
        let mut free = (0..52).filter(|c| !board.contains(c));
        example = [free.next().unwrap(), free.next().unwrap()];
    }
    let large = !order.is_multiple_of(2);
    let called = (order % 4 >= 2) ^ (large && order < 4);
    turn_board(
        board.try_into().map_err(|_| "Invalid preset board.")?,
        example,
        large,
        called,
    )
}
