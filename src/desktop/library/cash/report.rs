//! One row per verified physical flop. The table uses original deal order for display.
mod board;
mod filter;
mod order;
mod view;
use super::{INVALID, Index};
use std::sync::atomic::{AtomicBool, Ordering};
pub(super) use view::show;
use wsolver::{
    reports::flops::strategy::{Status, cash::Saved},
    table::heads_up::cash,
};

pub(super) const ENTRY: &str = "Compare flops";

pub(super) struct Comparison {
    data: Saved,
    order: order::Order,
    filters: filter::Filters,
    boards: Vec<board::Board>,
    detail: Option<board::Board>,
    return_to: Option<usize>,
    pot: f32,
    paths: [usize; 4],
    active: usize,
    focus: bool,
}

pub(super) fn load(
    index: &Index,
    rows: [usize; 4],
    raised: bool,
    cancel: &AtomicBool,
) -> Result<Box<Comparison>, String> {
    let line = cash::LINES[usize::from(raised)];
    let mut data = Saved::new(line, 8, cancel)?;
    let pot = if raised { 5. } else { 2. };
    let mut boards = vec![];
    for i in rows {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let item = index.items.get(i).ok_or(INVALID)?;
        if item.source.parent != "hu20"
            || item.source.node != Some(data.chart().ok_or(INVALID)?.node)
            || item.pot != pot
        {
            return Err(INVALID.into());
        }
        let (_, study) = index.open(i)?;
        data.add(&study.solved, cancel).map_err(|_| INVALID)?;
        boards.push(board::Board {
            row: i,
            cards: study.board.try_into().map_err(|_| INVALID)?,
        });
    }
    // Button response is first on screen. Use exact action keys, never DFS indices.
    let bet = format!("bet:{}", pot / 2.);
    let path = |line: &[&str], player: usize, choices: [&str; 2]| {
        data.decisions()
            .iter()
            .find(|d| {
                d.player == player
                    && d.line == line
                    && d.choices.iter().map(|c| c.key.as_str()).eq(choices)
            })
            .map(|d| d.index)
            .ok_or(INVALID)
    };
    let paths = [
        path(&[&bet], 1, ["fold", "call"])?,
        path(&[], 0, ["check", &bet])?,
        path(&["check"], 1, ["check", &bet])?,
        path(&["check", &bet], 0, ["fold", "call"])?,
    ];
    if data.decisions().len() != paths.len() {
        return Err(INVALID.into());
    }
    Ok(Box::new(Comparison {
        data,
        order: order::Order::default(),
        filters: filter::Filters::new(),
        boards,
        detail: None,
        return_to: None,
        pot,
        paths,
        active: 0,
        focus: true,
    }))
}

impl Comparison {
    pub(super) fn inspecting(&self) -> bool {
        self.detail.is_some()
    }
    fn board(&self, cards: [u8; 3]) -> board::Board {
        *self
            .boards
            .iter()
            .find(|b| cards.iter().all(|c| b.cards.contains(c)))
            .expect("verified saved board")
    }
}

fn values(row: &wsolver::reports::flops::strategy::Row) -> Option<(f64, f64)> {
    match &row.status {
        Status::Complete(strategy) => Some((strategy.frequencies[1], strategy.ev)),
        _ => None,
    }
}
