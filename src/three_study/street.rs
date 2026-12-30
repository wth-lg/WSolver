//! Inspect the same live decision over all possible next cards.
use super::{action, big_blinds, estimate, select, summary};
use chop_solver::cards::{card_name, parse_board};
use serde_json::{Value, json};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::three::physical::{HandFilter, study::Study};

const USAGE: &str = "use --street NODE BOARD [--prices] [--hands SEAT RANGE]";

pub(super) fn report(study: &Study, args: &[String], cancel: &AtomicBool) -> Result<Value, String> {
    let started = Instant::now();
    let [id, raw, tail @ ..] = args else {
        return Err(USAGE.into());
    };
    let id = id
        .parse::<usize>()
        .map_err(|_| "use a nonnegative node number")?;
    let board = parse_board(raw)?;
    let plan = study.prepare_auto(cancel)?;
    let node = plan.layout.tree().node(id).ok_or("unknown betting node")?;
    let seat = node
        .actor()
        .ok_or("choose a decision before betting ends")?;
    let cards = plan.layout.cards();
    if node.board_len() != board.len() + 1 || cards.lookup(&board).is_none() {
        return Err("enter the ordered board one card before this decision".into());
    }
    let mut rest = tail;
    let mut selected = None;
    let mut prices = false;
    while !rest.is_empty() {
        match rest {
            [flag, more @ ..] if flag == "--prices" && !prices => {
                prices = true;
                rest = more;
            }
            [flag, s, h, more @ ..] if flag == "--hands" && selected.is_none() => {
                selected = Some(select(cards, &board, s, h)?);
                rest = more;
            }
            _ => return Err(USAGE.into()),
        }
    }
    let actions = node
        .choices()
        .map(|a| action(node, seat, a))
        .collect::<Vec<_>>();
    // Every child has a larger index than its parent. A single backwards
    // pass recovers the path without a parent table or a second tree.
    let mut line = Vec::new();
    let mut target = id;
    for at in (0..id).rev() {
        let p = plan.layout.tree().node(at).unwrap();
        if let Some(a) = p.choices().find(|(_, c)| c.index() == target) {
            let actor = p.actor().unwrap();
            let mut entry = action(p, actor, a);
            entry["node"] = json!(at);
            entry["seat"] = json!(actor + 1);
            entry["after_card"] = json!(p.board_len() > board.len());
            line.push(entry);
            target = at;
        }
    }
    line.reverse();
    let estimate = estimate(&plan);
    let mib = study.memory_mib;
    let solution = plan.layout.solve_auto(plan.options, cancel, |_| {})?;
    let mut result = summary(&solution, started, mib, cancel)?;
    let pricing = Instant::now();
    let filter = selected.as_ref().map(|s| HandFilter {
        seat: s.seat,
        hands: &s.hands,
    });
    let r = if prices {
        solution
            .profile
            .priced_actions(id, &board, filter, solution.workers, mib, cancel)?
    } else {
        solution
            .profile
            .filtered_actions(id, &board, filter, solution.workers, mib, cancel)?
    };
    result["street_ms"] = json!(pricing.elapsed().as_secs_f64() * 1000.);
    let rows = r
        .rows
        .iter()
        .map(|row| {
            json!({
                "card":card_name(row.card), "prior_probability":row.prior_probability,
                "reach_given_card":row.reach, "probability":row.probability,
                "rates":row.rates,"net_bb":big_blinds(row.net),
            })
        })
        .collect::<Vec<_>>();
    let selection =
        selected.map(|s| json!({"seat":s.seat+1,"range":s.text,"matched":s.hands.len()}));
    let report = json!({
        "node":id, "line":line, "board":board.iter().copied().map(card_name).collect::<Vec<_>>(),
        "next":if board.len()==3 {"turn"} else {"river"},
        "filter":selection,"seat":r.seat+1,"actions":actions,"priced":prices,
        "reach_given_board":r.reach,"rates":r.rates,"net_bb":big_blinds(r.net),
        "cards":rows,"workers":r.cost.workers,"query_bytes":r.cost.bytes,
        "scope":"The filter selects deals after solving. Prior card odds use the visible board and those deals. Reach includes all bets up to this node, even those on the next street. Probability and action rates are conditional on reaching it. Prices follow the original strategies and measure net bb from the study start."
    });
    Ok(json!({"estimate":estimate,"result":result,"street":report}))
}
