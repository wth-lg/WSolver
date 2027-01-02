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
