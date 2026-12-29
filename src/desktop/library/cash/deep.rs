//! Six-handed starts with two assumed flop ranges. Decode only the selected snapshot.
use super::{INVALID, Item, Pair, Setup, Study};
use crate::desktop::model::{class, class_index};
use chop_solver::{cards::parse_board, range::parse_range};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const BOARDS: [&str; 3] = ["As 7d 2c", "8h 7h 5c", "Qc Qd 6c"];

static FILES: [Pair; 6] = [
    pair!("sixmax100-v1", "btn-bb-open-call-1"),
    pair!("sixmax100-v1", "btn-bb-open-call-2"),
    pair!("sixmax100-v1", "btn-bb-open-call-3"),
    pair!("sixmax100-v1", "btn-sb-3bet-call-1"),
    pair!("sixmax100-v1", "btn-sb-3bet-call-2"),
    pair!("sixmax100-v1", "btn-sb-3bet-call-3"),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(in crate::desktop) enum Family {
    BigBlind,
    SmallBlind,
}

impl Family {
    pub(super) fn rows(self) -> std::ops::Range<usize> {
        let start = match self {
            Self::BigBlind => 0,
            Self::SmallBlind => BOARDS.len(),
        };
        start..start + BOARDS.len()
    }

    // Recover the original class weights from the physical setups. No pair
    // can hit all three disjoint boards. Recheck every surviving combination
    // on each board before offering the shorter, editable notation.
    pub(in crate::desktop) fn ranges(self) -> Result<[String; 2], String> {
        let mut classes = [BTreeMap::new(), BTreeMap::new()];
        let mut seen = Vec::new();
        let mut samples = Vec::new();
        Index::get()?;
        for file in &FILES[self.rows()] {
            let s: Setup = serde_json::from_slice(file.setup)
                .map_err(|_| "The reference setup is unavailable.")?;
            let board = parse_board(&s.board)?;
            if board.len() != 3 || board.iter().any(|c| seen.contains(c)) {
                return Err("The reference flops overlap.".into());
            }
            seen.extend_from_slice(&board);
            let hands = [parse_range(&s.oop, &[])?, parse_range(&s.ip, &[])?];
            for (all, seat) in classes.iter_mut().zip(&hands) {
                for h in seat {
                    all.insert(class_index(h.cards), h.weight);
                }
            }
            samples.push((board, hands));
        }
        let ranges = classes.map(|seat| {
            seat.into_iter()
                .map(|(id, w)| {
                    let name = class(id);
                    if w == 1. { name } else { format!("{name}:{w}") }
                })
                .collect::<Vec<_>>()
                .join(", ")
        });
        for (board, hands) in samples {
            for (text, expected) in ranges.iter().zip(hands) {
                if parse_range(text, &board)? != expected {
                    return Err("The reference weights do not match.".into());
                }
            }
        }
        Ok(ranges)
    }
}
#[derive(Deserialize)]
pub(super) struct Index {
    version: u32,
    collection: String,
    method: String,
    storage: String,
    units: String,
    starting_stack: f32,
    blinds: [f32; 2],
    rake: f32,
    ranges: String,
    pub(super) items: [Item<Line>; FILES.len()],
}

#[derive(Deserialize)]
pub(super) struct Line {
    pub(super) postflop_seats: [String; 2],
    pub(super) line: String,
    pub(super) matched_per_seat: f32,
    pub(super) dead_blind: f32,
}

impl Index {
    pub(super) fn get() -> Result<&'static Self, &'static str> {
        static INDEX: OnceLock<Result<Index, &'static str>> = OnceLock::new();
        INDEX.get_or_init(Self::read).as_ref().map_err(|&e| e)
    }

    fn read() -> Result<Self, &'static str> {
        let index: Self =
            serde_json::from_slice(asset!("sixmax100-v1", "index.json")).map_err(|_| INVALID)?;
        if index.version != 1
            || index.collection != "sixmax100"
            || index.units != "bb"
            || index.method != "Compact Stock"
            || index.storage != "physical f32"
            || index.starting_stack != 100.
            || index.blinds != [0.5, 1.]
            || index.rake != 0.
            || index.ranges != "Assumed ranges"
        {
            return Err(INVALID);
        }
        for (i, (item, file)) in index.items.iter().zip(&FILES).enumerate() {
            let (seat, matched, dead, line) = if i < BOARDS.len() {
                ("BB", 2.5, 0.5, "BTN opens to 2.5, SB folds, BB calls 1.5")
            } else {
                (
                    "SB",
                    9.,
                    1.,
                    "BTN opens to 2.5, SB raises to 9, BB folds, BTN calls 6.5",
                )
            };
            if !item.matches(file)
                || item.board != BOARDS[i % BOARDS.len()]
                || item.source.postflop_seats != [seat, "BTN"]
                || item.source.line != line
                || item.source.matched_per_seat != matched
                || item.source.dead_blind != dead
                || item.pot != 2. * matched + dead
                || item.stack != 100. - matched
            {
                return Err(INVALID);
            }
        }
        Ok(index)
    }

    pub(super) fn open(&self, row: usize) -> Result<(Setup, Study), &'static str> {
        let item = self.items.get(row).ok_or(INVALID)?;
        let (setup, study) = item.open(&FILES[row])?;
        let menus = setup.menus.as_deref().ok_or(INVALID)?;
        if menus.cap != 0
            || menus.threshold != 95
            || setup.threads != "8"
            || !study.solved.tree().spot().locks.is_empty()
        {
            return Err(INVALID);
        }
        for (street, size) in menus.streets.iter().zip(["50", "50", "75"]) {
            for seat in street.as_ref().ok_or(INVALID)? {
                if seat.bets != size || !seat.raises.is_empty() || seat.allin {
                    return Err(INVALID);
                }
            }
        }
        Ok((setup, study))
    }
}

#[test]
fn each_six_max_flop_reopens_with_the_saved_prices() {
    let index = Index::get().unwrap();
    for (i, pair) in FILES.iter().enumerate() {
        let (_, study) = index.open(i).unwrap();
        assert!(study.reopened && study.entry == 0);
        assert_eq!(study.solved.compact_snapshot().unwrap(), pair.snapshot);
    }
}
