use super::{Error, Setup, chart::Opening, publish, save};
use crate::desktop::model::{Compact, Limits, Storage, menus::Menus};
use chop_solver::{
    cards::{card_name, parse_board},
    range::{Combo, parse_range},
};
use serde_json::{Value, json};
use std::path::Path;

struct Family {
    id: &'static str,
    first: &'static str,
    line: &'static str,
    matched: f32,
    dead: f32,
    // Assumed factors per combination, first player then button. Omitted hands have zero weight.
    ranges: [&'static str; 2],
}

const FAMILIES: [Family; 2] = [
    Family {
        id: "btn-bb-open-call",
        first: "BB",
        line: "BTN opens to 2.5, SB folds, BB calls 1.5",
        matched: 2.5,
        dead: 0.5,
        ranges: [
            "22-JJ,A2s-AQs,QJs,QTs,JTs,J9s,T9s,T8s,98s,97s,87s,86s,76s,75s,65s,64s,54s,\
             A8o-AQo:0.5,K9o+:0.5,Q9o+:0.5,J9o+:0.5,T9o:0.5,QQ-KK:0.5,AA:0.25,AK:0.25",
            "22+,AT+,KT+,QT+,JT,A2s-A9s,T9s,98s,87s,76s,65s,54s,\
             K7s-K9s:0.5,Q8s-Q9s:0.5,J7s-J9s:0.5,T8s:0.5,97s:0.5,86s:0.5,75s:0.5,64s:0.5,\
             A8o-A9o:0.5,K9o:0.5,Q9o:0.5,J9o:0.5,T9o:0.5",
        ],
    },
    Family {
        id: "btn-sb-3bet-call",
        first: "SB",
        line: "BTN opens to 2.5, SB raises to 9, BB folds, BTN calls 6.5",
        matched: 9.,
        dead: 1.,
        ranges: [
            "QQ+,AK,TT-JJ:0.5,AQ:0.5,KQs:0.5,AJs:0.5,A2s-A5s:0.25,JTs:0.25,T9s:0.25",
            "66-QQ,AQs,AJs,KQs,QJs,JTs,AKs:0.5,ATs:0.5,KJs:0.5,T9s:0.5,98s:0.5,\
             AQo:0.5,KK+:0.25,AKo:0.25",
        ],
    },
];

// Keep only board-compatible exact hands in a setup. The solver handles private overlap.
fn text(hands: &[Combo]) -> String {
    hands
        .iter()
        .map(|h| {
            let [hi, lo] = h.cards;
            let mut s = card_name(lo) + &card_name(hi);
            if h.weight != 1. {
                s.push_str(&format!(":{}", h.weight));
            }
            s
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn openings() -> Result<Vec<Opening>, Error> {
    let mut menus = Menus::new(0, "50");
    menus.cap = 0;
    for seat in menus.streets[2].as_mut().unwrap() {
        seat.bets = "75".into();
    }
    let mut items = Vec::new();
    for family in FAMILIES {
        for (i, board) in ["As 7d 2c", "8h 7h 5c", "Qc Qd 6c"].into_iter().enumerate() {
            let public = parse_board(board)?;
            let oop = parse_range(family.ranges[0], &public)?;
            let ip = parse_range(family.ranges[1], &public)?;
            let mut pairs = 0;
            let mut mass = 0.;
            for a in &oop {
                for b in &ip {
                    if !a.overlaps(b) {
                        pairs += 1;
                        mass += f64::from(a.weight * b.weight);
                    }
                }
            }
            let setup = Setup {
                board: board.into(),
                pot: (2. * family.matched + family.dead).to_string(),
                stack: (100. - family.matched).to_string(),
                oop: text(&oop),
                ip: text(&ip),
                bets: "50".into(),
                menus: Some(Box::new(menus.clone())),
                threads: "8".into(),
                target: "0.1".into(),
                limits: Limits {
                    max_iterations: 500,
                    max_seconds: 60,
                    max_memory_mb: 1024,
                    storage: Storage::F32,
                    isomorphism: false,
                    compact: Some(Compact::Stock),
                },
                line: vec![],
            };
            items.push(Opening {
                id: format!("{}-{}", family.id, i + 1),
                setup,
                source: json!({
                    "postflop_seats":[family.first,"BTN"], "line":family.line,
                    "matched_per_seat":family.matched, "dead_blind":family.dead,
                    "hands":[oop.len(),ip.len()], "compatible_pairs":pairs, "pair_mass":mass
                }),
            });
        }
    }
    Ok(items)
}

#[test]
#[ignore = "offline six-max build, requires WSOLVER_CASH_DIR and a dedicated solve budget"]
fn generate() -> Result<(), Error> {
    publish("sixmax100", |stage: &Path| {
        let mut rows = Vec::new();
        for Opening { id, setup, source } in openings()? {
            let study = save(stage, &mut rows, &id, &setup, source)?;
            assert!(study.solved.tree().spot().locks.is_empty());
        }
        assert_eq!(rows.len(), 6);
        Ok(json!({
            "version":1, "collection":"sixmax100", "wsolver":env!("CARGO_PKG_VERSION"),
            "units":"bb", "starting_stack":100, "blinds":[0.5,1], "rake":0,
            "ranges":"Assumed ranges", "method":"Compact Stock", "storage":"physical f32",
            "items":rows,
        }))
    })
}
