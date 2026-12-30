//! Local action prices and optional independent re-solves at a single decision.
use super::{Action, action, estimate, reading, summary};
use chop_solver::cards::{card_name, parse_board};
use serde_json::{Value, json};
use std::{sync::atomic::AtomicBool, time::Instant};
use wsolver::three::physical::{
    Evaluator, Stop,
    sizing::{Menu, Outcome, Review, Trial},
    study::Study,
};

pub(super) const SCOPE: &str = "Local loss compares each hand's best remaining move with its best original move, holding all later play fixed. Re-solves change one menu and allow every seat to adapt from the start. Best replies respect each game's locks. The lead threshold is a reporting rule. No multiplayer convergence or value bound is implied.";

const USAGE: &str = "use --sizes NODE BOARD [--keep COUNT [--margin-bb AMOUNT]]";

fn amounts(keep: &[u32]) -> Vec<f64> {
    keep.iter().map(|&v| f64::from(v) / 100.).collect()
}

fn local(r: &Review, menu: &Menu, actions: &[Action]) -> Result<Value, String> {
    let mut rows = Vec::with_capacity(r.rows.len());
    for row in &r.rows {
        let largest = row.largest.map(|c| {
            let find = |a| actions.iter().position(|&x| x == a).unwrap();
            json!({"hand":c.cards.map(card_name).concat(),"share":c.share,
                "loss_bb":c.loss/100.,"from_index":find(c.from),"to_index":find(c.to)})
        });
        rows.push(json!({
            "sizes_bb":amounts(&row.sizes),"best_ev_bb":row.value/100.,"loss_bb":row.loss/100.,
            "affected_share":row.affected,"removed_frequency":row.removed,
            "largest_hand_change":largest,"rule":menu.restriction(&row.sizes)?,
        }));
    }
    Ok(json!({"played_bb":r.played/100.,"point_probability":r.probability,"rows":rows}))
}

fn result(t: &Trial) -> Value {
    json!({
        "sizes_bb":amounts(&t.sizes),"peak_bytes":t.peak_bytes,
        "workers":t.workers,"total_ms":t.elapsed.as_secs_f64()*1000.,
        "evaluator":match t.evaluator {Evaluator::Deals=>"deals",Evaluator::Hands=>"hands"},
        "stop":match t.stop {Stop::Target=>"target",Stop::Rounds=>"rounds",Stop::Time=>"time"},
        "kept":reading(t.kept),"last":reading(t.last),"reach_given_board":t.reach,
        "rates":t.rates,"conditional_bb":t.conditional.map(|v|v/100.),
    })
}

fn options(tail: &[String]) -> Result<Option<(usize, f64)>, String> {
    let [flag, n, more @ ..] = tail else {
        return if tail.is_empty() {
            Ok(None)
        } else {
            Err(USAGE.into())
        };
    };
    if flag != "--keep" {
        return Err(USAGE.into());
    }
    let k = n
        .parse::<usize>()
        .map_err(|_| "provide the number of bet or raise sizes to keep")?;
    let invalid = "use a finite nonnegative margin in big blinds";
    let margin = match more {
        [] => 0.,
        [key, v] if key == "--margin-bb" => v.parse::<f64>().map_err(|_| invalid)?,
        _ => return Err(USAGE.into()),
    };
    if margin < 0. || !(margin * 100.).is_finite() {
        return Err(invalid.into());
    }
    Ok(Some((k, margin)))
}

pub(super) fn report(s: &Study, args: &[String], cancel: &AtomicBool) -> Result<Value, String> {
    let [id, text, tail @ ..] = args else {
        return Err(USAGE.into());
    };
    let started = Instant::now();
    let id = id.parse().map_err(|_| "use a nonnegative node number")?;
    let board = parse_board(text)?;
    let retry = options(tail)?;
    let plan = s.prepare_auto(cancel)?;
    let menu = Menu::at(&plan.layout, id, &board)?;
    let node = plan.layout.tree().node(id).unwrap();
    let actions = node
        .choices()
        .map(|a| action(node, menu.seat(), a))
        .collect::<Vec<_>>();
    let mut report = json!({"estimate":estimate(&plan),"sizes":{
        "node":id,"board":board.iter().copied().map(card_name).collect::<Vec<_>>(),
        "seat":menu.seat()+1,"actions":actions,"sizes_bb":amounts(menu.sizes()),
    }});
    if let Some((count, margin)) = retry {
        drop(plan);
        let batch = menu.compare_batch(s, count, cancel, |_| {})?;
        let c = batch.comparison;
        let ranking = c.rank(margin * 100.)?;
        let mut trials = Vec::new();
        for (i, t) in c.rows.iter().enumerate() {
            let mut row = result(t);
            let diff = c.difference(i).unwrap();
            row["change_from_start_bb"] = json!(diff.from_start.map(|v| v / 100.));
            row["change_conditional_bb"] = json!(diff.conditional.map(|v| v / 100.));
            row["rule"] = json!(menu.restriction(&t.sizes)?);
            trials.push(row);
        }
        let (status, leader) = match ranking.outcome {
            Outcome::Unplayed => ("unplayed", None),
            Outcome::OffTarget => ("off_target", None),
            Outcome::Single => ("single", None),
            Outcome::Close => ("close", None),
            Outcome::Ahead(i) => ("measured_lead", Some(amounts(&c.rows[i].sizes))),
        };
        let sizes = &mut report["sizes"];
        sizes["local"] = json!(
            c.local
                .as_ref()
                .map(|r| local(r, &menu, &c.actions))
                .transpose()?
        );
        sizes["comparison"] = json!({
            "keep":count,"margin_bb":margin,"board_chance":c.board_chance,
            "game_limit":batch.limit,"batch_peak_bytes":batch.peak_bytes,
            "reference":result(&c.reference),"trials":trials,
            "order_zero_based":ranking.order,"status":status,"leading_sizes_bb":leader,
            "lead_bb":ranking.lead.map(|v|v/100.),"largest_gain_bb":ranking.largest_gain/100.,
            "threshold_bb":ranking.threshold/100.,
        });
    } else {
        let solved = plan.layout.solve_auto(plan.options, cancel, |_| {})?;
        report["result"] = summary(&solved, started, s.memory_mib, cancel)?;
        let f = solved.profile.analyze_with_workers(
            id,
            &board,
            solved.workers,
            s.memory_mib,
            cancel,
        )?;
        let sizes = &mut report["sizes"];
        sizes["local"] = if f.decision.rates.is_some() {
            local(&f.sizes()?, &menu, &f.actions)?
        } else {
            Value::Null
        };
        sizes["rates"] = json!(f.decision.rates);
        sizes["reach_given_board"] = json!(f.decision.reach);
    }
    report["sizes"]["total_ms"] = json!(started.elapsed().as_secs_f64() * 1000.);
    Ok(report)
}
