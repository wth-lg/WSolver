//! Compare CFR strategies at one exact public decision.
use super::{Evaluator, Stop, Study, priced, reading};
use chop_solver::cards::{card_name, parse_board};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

pub(super) const SCOPE: &str = "Two fresh solves. Each effect copies the other run's action mix here only on hands reached in both runs, leaving all other choices unchanged. Kept and last measure replies respecting locks. Per-action prices try the move once. Best follow-up frees the acting player. Distances are total variation in [0,1]. No multiplayer convergence guarantee.";

pub(super) fn report(
    study: &Study,
    id: &str,
    cards: &str,
    method: &str,
    cancel: &AtomicBool,
) -> Result<Value, String> {
    let id = id
        .parse::<usize>()
        .map_err(|_| "use a nonnegative node number")?;
    let board = parse_board(cards)?;
    let comparison = study.compare_at(id, &board, method, cancel, |_| {})?;
    let plan = study.prepare_auto(cancel)?;
    let node = plan.layout.tree().node(id).unwrap();
    let runs = comparison.trials().each_ref().map(|t| {
        json!({
            "method":t.method,"name":t.name,"checks":t.checks,"workers":t.workers,
            "stop":match t.stop{Stop::Target=>"target",Stop::Rounds=>"rounds",Stop::Time=>"time"},
            "evaluator":match t.evaluator{Evaluator::Deals=>"deals", Evaluator::Hands=>"hands"},
            "kept":reading(t.kept),"last":reading(t.last),
            "decision":priced(&t.analysis,node,&board),
        })
    });
    let changes =
        comparison.changes().map(|c| {
            let shared =
                c.shared.map(|s| {
                    let effects=s.effects.map(|e|json!({
                "coverage":e.coverage, "here_bb":e.here/100.,"from_start_bb":e.from_start/100.
            }));
                    let hands=comparison.trials()[0].analysis.decision.hands.iter().enumerate()
             .filter_map(|(i,h)|{
                let v=comparison.hand_change(i)?;
                Some(json!({"cards":h.cards.map(card_name).concat(),"distance":v.distance,
                "delta_bb":v.delta.map(|x|x/100.)}))
             }).collect::<Vec<_>>();
                    json!({"hand_distance":s.distance,"effects":effects,"hands":hands})
                });
            json!({"rate_distance":c.distance,"hand_overlap":c.overlap,"shared":shared})
        });
    Ok(json!({"methods":{"runs":runs,"changes":changes,"peak_bytes":comparison.peak_bytes()}}))
}
