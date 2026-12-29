mod flop;
mod picker;
mod practice;
mod report;
mod river;
pub(in crate::desktop) use picker::{Book, Start};

use super::Setup;
use crate::desktop::model::{Compact, Study};
use chop_solver::cards::parse_board;
use serde::Deserialize;
use wsolver::{Stop, navigation::Method};

struct Pair {
    id: &'static str,
    setup: &'static [u8],
    snapshot: &'static [u8],
}

macro_rules! asset {
    ($name:expr) => {
        asset!("hu20-v1", $name)
    };
    ($dir:literal, $name:expr) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/cash/",
            $dir,
            "/",
            $name
        ))
    };
}

macro_rules! pair {
    ($id:literal) => {
        pair!("hu20-v1", $id)
    };
    ($dir:literal, $id:literal) => {
        Pair {
            id: $id,
            setup: asset!($dir, concat!($id, ".json")),
            snapshot: asset!($dir, concat!($id, ".sol")),
        }
    };
}

mod deep;
pub(in crate::desktop) use deep::Family;

static FILES: [Pair; 12] = [
    pair!("raise-as7d2c"),
    pair!("raise-as7d2c-4h"),
    pair!("raise-as7d2c-4h-qh"),
    pair!("raise-jhth8c"),
    pair!("raise-kc8c3c"),
    pair!("raise-9s9d4c"),
    pair!("limp-as7d2c"),
    pair!("limp-as7d2c-4h"),
    pair!("limp-as7d2c-4h-qd"),
    pair!("limp-jhth8c"),
    pair!("limp-kc8c3c"),
    pair!("limp-9s9d4c"),
];

#[derive(Deserialize)]
struct Index {
    version: u32,
    collection: String,
    method: String,
    storage: String,
    units: String,
    postflop_seats: [String; 2],
    chart_bytes: usize,
    items: [Item; FILES.len()],
}

#[derive(Deserialize)]
struct Item<S = Source> {
    id: String,
    board: String,
    pot: f32,
    stack: f32,
    rounds: u32,
    gap_pct: f64,
    stop: String,
    setup_bytes: usize,
    snapshot_bytes: usize,
    estimated_bytes: usize,
    source: S,
}

#[derive(Deserialize)]
struct Source {
    parent: String,
    node: Option<usize>,
}

const INVALID: &str =
    "Couldn’t verify this result. Your Study is unchanged. Choose Cancel to return.";

impl Item {
    fn matches_board(&self) -> bool {
        let Some((_, key)) = self.id.split_once('-') else {
            return false;
        };
        parse_board(&self.board).is_ok()
            && key.replace('-', "") == self.board.replace(' ', "").to_ascii_lowercase()
    }
}

impl Index {
    fn read() -> Result<Self, &'static str> {
        let index: Self = serde_json::from_slice(asset!("index.json")).map_err(|_| INVALID)?;
        if index.version != 1
            || index.collection != "hu20"
            || index.method != "Compact Stock"
            || index.storage != "physical f32"
            || index.units != "bb"
            || index.postflop_seats != ["BB", "BTN"]
            || index.chart_bytes != asset!("hu20.json").len()
        {
            return Err(INVALID);
        }
        for (item, file) in index.items.iter().zip(&FILES) {
            if !item.matches_board() || !item.matches(file) {
                return Err(INVALID);
            }
        }
        Ok(index)
    }

    fn open(&self, selected: usize) -> Result<(Setup, Study), &'static str> {
        self.items
            .get(selected)
            .ok_or(INVALID)?
            .open(&FILES[selected])
    }
}

impl<S> Item<S> {
    fn matches(&self, file: &Pair) -> bool {
        self.id == file.id
            && self.setup_bytes == file.setup.len()
            && self.snapshot_bytes == file.snapshot.len()
            && self.stop == "target"
            && (0.0..=0.1).contains(&self.gap_pct)
            && (1..=500).contains(&self.rounds)
    }

    fn open(&self, pair: &Pair) -> Result<(Setup, Study), &'static str> {
        let setup: Setup = serde_json::from_slice(pair.setup).map_err(|_| INVALID)?;
        if setup.board != self.board
            || setup.pot != self.pot.to_string()
            || setup.stack != self.stack.to_string()
            || setup.limits.compact != Some(Compact::Stock)
            || setup.limits.isomorphism
            || setup.target != "0.1"
            || !setup.line.is_empty()
        {
            return Err(INVALID);
        }
        let study = setup.restore(pair.snapshot).map_err(|_| INVALID)?;
        let Method::Compact(info) = study.solved.method() else {
            return Err(INVALID);
        };
        if study.stopped != Stop::Target
            || study.iterations != self.rounds
            || study.gap > 0.1
            || (study.gap - self.gap_pct).abs() > f64::EPSILON
            || info.estimated_bytes != self.estimated_bytes
            || study
                .decisions
                .iter()
                .any(|d| d.hands.is_empty() || d.missing_ev != 0.)
        {
            return Err(INVALID);
        }
        Ok((setup, study))
    }
}

#[test]
fn ready_studies_reopen_at_the_advertised_board_and_gap() {
    let index = Index::read().unwrap();
    for (i, item) in index.items.iter().enumerate() {
        let (_, study) = index.open(i).unwrap();
        assert!(study.reopened);
        assert_eq!(study.solved.tree().spot().board, item.board);
        assert_eq!(study.solved.compact_snapshot().unwrap(), FILES[i].snapshot);
    }
}
