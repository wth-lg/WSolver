//! Export one conditional result per board-legal Omaha holding.
//! Stream the rows so even the complete deck only needs one chart.

use chop_solver::cards::card_name;
use serde::{Deserialize, Serialize, Serializer};
use std::{io::Write, sync::atomic::AtomicBool};
use wsolver::equity::omaha::call::{Price, Row, chart};

#[derive(Deserialize)]
struct Request {
    board: String,
    pot_before_bet: f64,
    bet: f64,
    callers: String,
    after_bet: String,
    threads: usize,
}

#[derive(Serialize)]
struct Report<'a> {
    board: String,
    pot_before_bet: f64,
    bet: f64,
    pot_if_called: f64,
    break_even_share: f64,
    betting_hands: usize,
    rows: Rows<'a>,
}

#[derive(Serialize)]
struct Hand {
    cards: String,
    weight: f64,
    compatible_weight: f64,
    result: Option<Value>,
}

#[derive(Serialize)]
struct Value {
    win: f64,
    tie: f64,
    loss: f64,
    equity: f64,
    call_ev: f64,
}

struct Rows<'a> {
    price: Price,
    rows: &'a [Row],
}

impl Serialize for Rows<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let cards: [String; 52] = std::array::from_fn(|i| card_name(i as u8));
        serializer.collect_seq(self.rows.iter().map(|r| Hand {
            cards: r.hand.cards.map(|c| cards[c as usize].as_str()).concat(),
            weight: r.hand.weight,
            compatible_weight: r.mass,
            result: r.outcome.map(|o| Value {
                win: o.win,
                tie: o.tie,
                loss: o.loss,
                equity: o.equity(),
                call_ev: self.price.value(o),
            }),
        }))
    }
}

pub(super) fn export(path: &str, out: &mut impl Write) -> Result<(), String> {
    let req: Request = wsolver::from_json(&super::read_input(path)?)?;
    let price = Price::new(req.pot_before_bet, req.bet)?;
    let chart = chart(
        &req.board,
        [&req.callers, &req.after_bet],
        req.threads,
        &AtomicBool::new(false),
    )?
    .ok_or("Call calculation stopped")?;
    let report = Report {
        board: chart.board.map(card_name).concat(),
        pot_before_bet: req.pot_before_bet,
        bet: req.bet,
        pot_if_called: price.pot_if_called(),
        break_even_share: price.break_even(),
        betting_hands: chart.opponents,
        rows: Rows {
            price,
            rows: &chart.rows,
        },
    };
    serde_json::to_writer(out, &report).map_err(|e| e.to_string())
}
