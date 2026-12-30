//! Conditional runouts after a contested showdown before the river.
use super::{estimate, summary};
use chop_solver::cards::{card_name, parse_board, parse_card};
use serde_json::{Value, json};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::three::physical::{Cards, HandFilter, study::Study};

const USAGE: &str = "use --runouts NODE BOARD [--turn CARD] [--hands SEAT RANGE]";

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

pub(super) fn report(study: &Study, args: &[String], cancel: &AtomicBool) -> Result<Value, String> {
    let started = Instant::now();
    let [id, raw, tail @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut rest = tail;
    let id = id
        .parse::<usize>()
        .map_err(|_| "use a nonnegative node number")?;
    let board = parse_board(raw)?;
    let plan = study.prepare_auto(cancel)?;
    let n = plan.layout.tree().node(id).ok_or("unknown betting node")?;
    if n.actor().is_some() || n.live_mask().count_ones() < 2 || n.board_len() == 5 {
        return Err("choose a contested showdown before the river".into());
    }
    let cards = plan.layout.cards();
    if n.board_len() != board.len() || cards.lookup(&board).is_none() {
        return Err("enter the ordered board at the end of betting".into());
    }
    let mut turn = None;
    let mut selected = None;
    while !rest.is_empty() {
        match rest {
            [flag, c, more @ ..] if flag == "--turn" && turn.is_none() => {
                let c = parse_card(c)?;
                if board.len() != 3 || board.contains(&c) {
                    return Err("choose a new turn only after flop betting".into());
                }
                turn = Some(c);
                rest = more;
            }
            [flag, s, h, more @ ..] if flag == "--hands" && selected.is_none() => {
                selected = Some(select(cards, &board, s, h)?);
                rest = more;
            }
            _ => return Err(USAGE.into()),
        }
    }
    if let (Some(t), Some(f)) = (turn, &selected)
        && f.hands.iter().all(|h| h.contains(&t))
    {
        return Err("selected hands block that turn".into());
    }
    let pots = n.pots().ok_or("betting has not finished")?;
    let layers = pots
        .layers()
        .iter()
        .map(|p| {
            json!({
               "amount_bb":p.amount as f64/100.,
               "eligible":(0..3).filter(|&i|p.eligible&(1<<i)!=0).map(|i|i+1).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    let returned = pots
        .uncalled
        .map(|(seat, v)| json!({"seat":seat+1,"amount_bb":f64::from(v)/100.}));
    let committed = n
        .committed()
        .iter()
        .map(|&v| f64::from(v) / 100.)
        .collect::<Vec<_>>();
    let active = (0..3)
        .map(|i| n.live_mask() & (1 << i) != 0)
        .collect::<Vec<_>>();
    let estimate = estimate(&plan);
    let mib = study.memory_mib;
    let solution = plan.layout.solve_auto(plan.options, cancel, |_| {})?;
    let mut result = summary(&solution, started, mib, cancel)?;
    let pricing = Instant::now();
    let filter = selected.as_ref().map(|f| HandFilter {
        seat: f.seat,
        hands: &f.hands,
    });
    let r =
        solution
            .profile
            .filtered_outcomes(id, &board, filter, solution.workers, mib, cancel)?;
    let next = r.next_cards(turn)?;
    let chance = if let Some(t) = turn {
        r.next_cards(None)?
            .group(|c| c == t)
            .and_then(|g| g.probability)
    } else {
        None
    };
    result["runouts_ms"] = json!(pricing.elapsed().as_secs_f64() * 1000.);
    let rows=next.rows.iter().map(|r|json!({
      "card":card_name(r.card),"probability":r.value.probability,"net_bb":big_blinds(r.value.net),
    })).collect::<Vec<_>>();
    let selection =
        selected.map(|s| json!({"seat":s.seat+1,"range":s.text,"matched":s.hands.len()}));
    let report = json!({
        "node":id, "board":board.iter().copied().map(card_name).collect::<Vec<_>>(),
        "committed_bb":committed, "still_in":active,
        "contestable_bb":pots.total() as f64/100., "pots":layers, "uncalled":returned,
        "filter":selection, "reach_given_board":r.reach, "line_net_bb":big_blinds(r.net),
        "selected_turn":turn.map(card_name),"turn_probability":chance,
        "next":if board.len()==3 && turn.is_none(){"turn"}else{"river"},
        "net_bb":big_blinds(next.net), "cards":rows, "final_boards":r.rows.len(),
        "workers":r.cost.workers,"query_bytes":r.cost.bytes,
        "scope":"Prices use the solved strategy. Hand filters select deals after solving. Card probabilities are conditional on the line, filter and any selected turn. Net values are measured from the start of the study."
    });
    Ok(json!({"estimate":estimate,"result":result,"runouts":report}))
}
