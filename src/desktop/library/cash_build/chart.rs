//! Freeze all chart rows, including the raw average on unreachable classes.
use super::{Error, Setup};
use crate::desktop::model::{Compact, Limits, Storage, menus::Menus};
use chop_solver::cards::parse_board;
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;
use wsolver::{
    postflop::update::Schedule,
    table::{
        Action::{self, Call, Check, Fold, RaiseTo},
        Game, Menu, Tree,
        heads_up::{CLASSES, Flop, MAX_NODES, Options, Prepared},
    },
};

pub(super) struct Opening {
    pub id: String,
    pub setup: Setup,
    pub source: Value,
}

fn key(action: Action) -> String {
    match action {
        Fold => "fold".into(),
        Check => "check".into(),
        Call => "call".into(),
        RaiseTo(to) => format!("raise_to_ticks:{to}"),
    }
}

fn setup(board: &str, flop: &Flop) -> Setup {
    assert_eq!([flop.oop.seat, flop.ip.seat], [1, 0]);
    let mut menus = Menus::new(0, "50");
    menus.cap = 0;
    for seat in menus.streets[2].as_mut().unwrap() {
        seat.bets = "75".into();
    }
    Setup {
        board: board.into(),
        pot: flop.pot_bb().to_string(),
        stack: flop.stack_bb().to_string(),
        oop: flop.oop.text(),
        ip: flop.ip.text(),
        bets: "50".into(),
        menus: Some(Box::new(menus)),
        threads: "16".into(),
        target: "0.1".into(),
        limits: Limits {
            max_iterations: 500,
            max_seconds: 60,
            max_memory_mb: 2048,
            storage: Storage::F32,
            isomorphism: false,
            compact: Some(Compact::Stock),
        },
        line: vec![],
    }
}

pub(super) fn build() -> Result<(Value, Vec<Opening>), Error> {
    let game = Game {
        stacks: vec![40, 40],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: [vec![5], vec![15], vec![]]
            .map(|to| Menu { to, all_in: true })
            .into(),
    };
    let tree = Tree::new(&game, MAX_NODES)?;
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
    let cancel = &AtomicBool::new(false);
    let mut engine = Prepared::new(&tree, &pool, cancel)?.ok_or("cancelled")?;
    let options = Options {
        schedule: Schedule::Stock,
        max_iterations: 256,
        target_ticks: None,
    };
    let report = engine.train(options, cancel)?.ok_or("cancelled")?;
    assert_eq!(report.iterations, 256);
    let bb = f64::from(game.big_blind);
    let gap = report.evaluation.mean_gain / bb;
    assert!(gap <= 0.01);

    let mut pages = Vec::new();
    for i in 0..tree.node_count() {
        let node = tree.node(i).unwrap();
        let Some(actor) = node.actor() else { continue };
        let page = engine
            .chart(&report.policy, i, cancel)?
            .ok_or("cancelled")?;
        let choices: Vec<_> = node
            .choices()
            .map(|(a, child)| (key(a), child.index()))
            .collect();
        let rows: Vec<_> = (0..CLASSES)
            .map(|class| {
                let policy = report.policy.row(node, class).unwrap();
                let priced = page.classes[class].as_ref().map(|hand| {
                    let values: Vec<_> = hand.choices().iter().map(|a| a.ev / bb).collect();
                    assert!(values.iter().all(|v| v.is_finite()));
                    json!({"share": hand.share, "action_ev_bb": values})
                });
                json!({"policy": policy, "reached": priced})
            })
            .collect();
        pages.push(
            json!({"node":i, "actor":actor, "paid_ticks":node.bets(), "choices":choices,
            "reach":page.probability, "mix":page.mix, "classes":rows}),
        );
    }
    let chart = json!({
        "id":"hu20", "version":1, "ticks_per_bb":game.big_blind,
        "seats":["BTN","BB"], "stacks_ticks":game.stacks, "button":game.button, "small_blind_ticks":game.small_blind,
        "ante_ticks":game.ante, "rake":0, "limps":game.allow_limps,
        "raises_ticks":game.raises.iter().map(|m| &m.to).collect::<Vec<_>>(),
        "all_in":true, "prior":"uniform physical hands", "continuation":"checkdown",
        "method":"Stock", "rounds":report.iterations, "threads":pool.current_num_threads(),
        "gain_bb":report.evaluation.seats.map(|s|s.gain / bb), "mean_gain_bb":gap,
        "class_order":"heads_up::class_index", "ev_origin":"before posting", "pages":pages
    });

    let mut openings = Vec::new();
    for (exit, line) in [
        ("raise", [(0, RaiseTo(5)), (1, Call)]),
        ("limp", [(0, Call), (1, Check)]),
    ] {
        for board in ["As 7d 2c", "Jh Th 8c", "Kc 8c 3c", "9s 9d 4c"] {
            let cards = parse_board(board)?.try_into().unwrap();
            let f = engine
                .flop(&report.policy, &line, cards, cancel)?
                .ok_or("cancelled")?;
            let id = format!("{exit}-{}", board.replace(' ', "").to_lowercase());
            openings.push(Opening {
                id,
                setup: setup(board, &f),
                source: json!({"parent":"hu20", "node":f.node,
                    "line":line.map(|(seat, action)| (seat, key(action))),
                    "probability":f.preflop_probability, "given_board":f.probability,
                    "positive_pairs":f.positive_pairs}),
            });
        }
    }
    Ok((chart, openings))
}
