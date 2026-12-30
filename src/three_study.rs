//! Inspect and compare exact three-way postflop studies locally.
mod methods;
mod runouts;
mod sizes;
mod street;
use chop_solver::cards::{card_name, parse_board};
use serde_json::{Value, json};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::{
    from_json,
    postflop::update::METHODS,
    table::{Action, streets::Node},
    three::physical::{
        Adaptive, Analysis, Cards, Evaluator, Measurement, Profile, Solution, Stop,
        study::{AutoPlan, Study},
    },
};

const SCOPE: &str = "Unilateral changes against both fixed opponents in the entered tree. No multiplayer convergence guarantee.";

const LOCKED: &str = "Kept and last measure best replies respecting all fixed action shares. Unlocked frees only the replying seat. Action prices choose the indicated move once. Best follow-up is unrestricted for the acting seat. No multiplayer convergence guarantee.";

struct Selection<'a> {
    seat: usize,
    text: &'a str,
    hands: Vec<[u8; 2]>,
}

fn select<'a>(
    cards: &Cards,
    board: &[u8],
    id: &str,
    text: &'a str,
) -> Result<Selection<'a>, String> {
    let seat = match id {
        "1" => 0,
        "2" => 1,
        "3" => 2,
        _ => return Err("choose seat 1, 2 or 3".into()),
    };
    let hands = cards.matching_hands(seat, board, text)?;
    Ok(Selection { seat, text, hands })
}

fn big_blinds(net: Option<[f64; 3]>) -> Option<[f64; 3]> {
    net.map(|v| v.map(|t| t / 100.))
}

fn estimate(plan: &AutoPlan) -> Value {
    let l = &plan.layout;
    let q = plan.selection.estimate;
    let unit = match plan.selection.evaluator {
        Evaluator::Deals => "deals",
        Evaluator::Hands => "hands",
    };
    let stats = l.stats();
    let error = q.check(plan.options.memory_mib).err();
    let mut report = json!({
        "fits":error.is_none(), "reason":error,
        "combos":l.cards().hands().each_ref().map(Vec::len), "legal_deals":l.cards().triples(),
        "nodes":l.tree().node_count(), "public_decisions":stats.decisions,
        "rows":stats.rows, "strategy_entries":stats.cells,
        "evaluator":unit, "visits_per_pass":plan.selection.visits_per_pass,
        "dense_visits_per_pass":stats.visits, "max_visits":q.solve.visits,
        "game_bytes":q.game.retained_bytes,"training_table_bytes":q.solve.learned_bytes,
        "final_boards":q.game.ranks.final_boards,
        "build_bytes":q.game.build_bytes, "solve_bytes":q.solve.bytes,
        "peak_bytes":q.peak_bytes(), "solve_workers":q.solve.workers,
    });
    if !l.locks().is_empty() {
        report["locked_rows"] = json!(l.locks().len());
        report["lock_bytes"] = json!(l.locks().bytes());
    }
    report
}

fn reading(x: Measurement) -> Value {
    json!({
        "round":x.round, "elapsed_ms":x.elapsed.as_secs_f64()*1000.,
        "ev_bb":x.values.map(|v|v.policy/100.),
        "best_response_bb":x.values.map(|v|v.best_response/100.),
        "gain_bb":x.values.map(|v|v.gain().max(0.)/100.),
        "worst_gain_pct_pot":x.worst_pct,
    })
}

fn summary(
    x: &Solution<Adaptive>,
    started: Instant,
    mib: usize,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let mut report = json!({
        "total_ms":started.elapsed().as_secs_f64()*1000.,
        "workers":x.workers, "checks":x.checks,
        "stop":match x.stop {Stop::Target=>"target",Stop::Time=>"time",Stop::Rounds=>"rounds"},
        "kept":reading(x.kept), "last":reading(x.last)
    });
    if !x.profile.game().locks().is_empty() {
        let t = Instant::now();
        let vals = x
            .profile
            .evaluate_unlocked_with_workers(x.workers, mib, cancel)?;
        let extra: [f64; 3] = std::array::from_fn(|i| {
            ((vals[i].best_response - x.kept.values[i].best_response) / 100.).max(0.)
        });
        report["unlocked"] = json!({
            "best_response_bb":vals.map(|v|v.best_response/100.),
            "gain_bb":vals.map(|v|v.gain().max(0.)/100.),
            "extra_bb":extra,
            "worst_gain_pct_pot":100.*vals.into_iter().map(|v|v.gain()).fold(0.,f64::max) / f64::from(x.profile.game().tree().starting_pot()),
            "evaluation_ms":t.elapsed().as_secs_f64()*1000.,
        });
        report["reply_scope"] = json!("obey_locks");
    }
    Ok(report)
}

fn action(node: Node<'_>, seat: usize, (a, child): (Action, Node<'_>)) -> Value {
    let kind = match a {
        Action::Call => "call",
        Action::Check => "check",
        Action::Fold => "fold",
        Action::RaiseTo(_) if node.bets().iter().all(|&v| v == 0) => "bet",
        Action::RaiseTo(_) => "raise",
    };
    json!({
        "action":kind,
        "cost_bb":f64::from(child.committed()[seat]-node.committed()[seat])/100.,
        "to_bb":if let Action::RaiseTo(to)=a {Some(f64::from(to)/100.)} else {None},
        "child":child.index(), "next_seat":child.actor().map(|s|s+1),
        "board_len":child.board_len(),
    })
}

fn decision(
    p: &Profile<Adaptive>,
    workers: usize,
    id: usize,
    board: &[u8],
    budget: usize,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let node = p.game().tree().node(id).unwrap();
    if node.actor().is_none() {
        return Ok(json!({"node":id,"terminal":true}));
    }
    if node.board_len() > board.len() {
        return Ok(json!({"node":id,"board_len":node.board_len(),"needs_board":true}));
    }
    let q = p.analyze_with_workers(id, board, workers, budget, cancel)?;
    Ok(priced(&q, node, board))
}

fn priced(q: &Analysis, node: Node<'_>, board: &[u8]) -> Value {
    let d = &q.decision;
    let actions = node
        .choices()
        .map(|a| action(node, d.seat, a))
        .collect::<Vec<_>>();
    let hands=d.hands.iter().zip(&q.prices).map(|(h,price)|{
        let values=price.as_ref().map(|v|json!({
            "after_bb":v.after.iter().map(|u|u/100.).collect::<Vec<_>>(),
            "best_follow_up_bb":v.best.iter().map(|u|u/100.).collect::<Vec<_>>(),
            "policy_bb":v.policy/100.,
        }));
        let mut row=json!({"cards":h.cards.map(card_name).concat(),"share":h.share,"policy":h.policy,"prices":values});
        if let Some(mix)=h.lock {
            row["fixed_bp"]=json!(mix.shares().collect::<Vec<_>>());
        }
        row
    }).collect::<Vec<_>>();
    json!({
        "node":node.index(), "seat":d.seat+1, "board":board.iter().copied().map(card_name).collect::<Vec<_>>(),
        "board_chance":d.board_chance, "reach_given_board":d.reach,
        "actions":actions, "rates":d.rates, "hands":hands,
    })
}

fn compare(mut study: Study, cancel: &AtomicBool) -> Result<Value, String> {
    // Validate the input's own method too, even though every run replaces it.
    study.prepare_auto(cancel)?;
    let mut runs = Vec::new();
    for &(_, name, key) in METHODS {
        study.method = key.into();
        let started = Instant::now();
        let plan = study.prepare_auto(cancel)?;
        let mut run = json!({"method":key,"name":name,"estimate":estimate(&plan)});
        if plan.selection.estimate.check(study.memory_mib).is_ok() {
            let result = plan.layout.solve_auto(plan.options, cancel, |_| {})?;
            run["result"] = summary(&result, started, study.memory_mib, cancel)?;
        }
        runs.push(run);
    }
    Ok(json!({"runs":runs}))
}

pub(super) fn run(path: &str, args: &[String]) -> Result<String, String> {
    let study: Study = from_json(&super::read_input(path)?)?;
    let cancel = &AtomicBool::new(false);
    let mut report = match args {
        [flag] if flag == "--estimate" => {
            json!({"estimate":estimate(&study.prepare_auto(cancel)?)})
        }
        [flag] if flag == "--compare" => compare(study.clone(), cancel)?,
        [flag, id, board, vs, method] if flag == "--at" && vs == "--versus" => {
            methods::report(&study, id, board, method, cancel)?
        }
        [flag, rest @ ..] if flag == "--sizes" => sizes::report(&study, rest, cancel)?,
        [flag, rest @ ..] if flag == "--street" => street::report(&study, rest, cancel)?,
        [flag, rest @ ..] if flag == "--runouts" => runouts::report(&study, rest, cancel)?,
        _ => {
            let started = Instant::now();
            let plan = study.prepare_auto(cancel)?;
            let (id, board) = match args {
                [] => (0, plan.layout.cards().start().to_vec()),
                [flag, id, text] if flag == "--at" => {
                    let node = id
                        .parse::<usize>()
                        .map_err(|_| "use a nonnegative node number")?;
                    let board = parse_board(text)?;
                    plan.layout.columns(node,&board).ok_or("choose a decision and the exact ordered board, including the starting cards")?;
                    (node, board)
                }
                _ => {
                    return Err(
                        "use three-study FILE [--estimate | --compare | --at NODE BOARD [--versus METHOD] | --runouts NODE BOARD | --street NODE BOARD | --sizes NODE BOARD]".into(),
                    );
                }
            };
            let cost = estimate(&plan);
            let solution = plan.layout.solve_auto(plan.options, cancel, |_| {})?;
            let mut result = summary(&solution, started, study.memory_mib, cancel)?;
            let pricing = Instant::now();
            let row = decision(
                &solution.profile,
                solution.workers,
                id,
                &board,
                study.memory_mib,
                cancel,
            )?;
            result["decision_ms"] = json!(pricing.elapsed().as_secs_f64() * 1000.);
            json!({"estimate":cost,"result":result,"decision":row})
        }
    };
    report["scope"] = json!(if report.get("methods").is_some() {
        methods::SCOPE
    } else if report.get("sizes").is_some() {
        sizes::SCOPE
    } else if study.locks.is_empty() {
        SCOPE
    } else {
        LOCKED
    });
    report["version"] = json!(env!("CARGO_PKG_VERSION"));
    report["study"] = json!(study);
    Ok(report.to_string())
}
