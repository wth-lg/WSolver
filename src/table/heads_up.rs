//! Exact two-seat Hold’em showdowns before any public or dead cards.
//!
//! Grouping is lossless when each seat's prior and preflop play are invariant
//! under suit relabeling and the board runs out without further decisions.
//! For such a line, weight each cell by both seats' **per-combo** weights and
//! action likelihoods. The counts already include card removal and multiplicity.
//! For a known flop or suit-specific play, return to the physical combos.

pub mod cash;
mod evaluate;
pub use evaluate::{
    ActionValue, Chart, Evaluation, Flop, FlopRange, MAX_NODES, Options, Policy, Prepared, Reach,
    ReachedClass, Report,
};

use chop_solver::{
    cards::{rank, suit},
    equity::{BOARDS, COMBOS, combo_cards, equities},
};
use rayon::{ThreadPool, prelude::*};

pub const CLASSES: usize = 13 * 13;

/// Row-major chart index of a native [combo_cards] ID, or None outside the deck.
/// AA is 0, AKs is 1, AKo is 13 and 22 is 168.
pub fn class_index(combo: usize) -> Option<usize> {
    if combo >= COMBOS {
        return None;
    }
    let [a, b] = combo_cards(combo); // Higher card first.
    let (hi, lo) = (12 - rank(a), 12 - rank(b));
    let (row, col) = if suit(a) == suit(b) {
        (hi, lo)
    } else {
        (lo, hi)
    };
    Some(usize::from(row * 13 + col))
}

/// Ordered disjoint hole pairs and board totals from the row seat's perspective.
/// Wins, ties and losses sum to `pairs * BOARDS` (see [BOARDS]). Even the
/// largest cell fits in u32 because it has at most 12 × 12 pairs. Widen
/// before summing cells or multiplying by payoffs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Matchup {
    pub pairs: u32,
    pub wins: u32,
    pub ties: u32,
    pub losses: u32,
}

/// One seat’s physical holdings and their aggregated showdowns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    members: [u16; 12],
    len: u8,
    /// Opponent columns in the same [class_index] order as the rows.
    pub against: [Matchup; CLASSES],
}

impl Row {
    /// All four suited, six paired or twelve offsuit native IDs in ascending order.
    pub fn combos(&self) -> &[u16] {
        &self.members[..usize::from(self.len)]
    }
}

/// Build all [CLASSES] rows in [class_index] order using the caller's pool.
/// For example, `rows[1].against[0]` counts AKs against AA. The first call
/// to [equities] expands the dependency's shared lookup table.
pub fn matchups(pool: &ThreadPool) -> Box<[Row]> {
    let mut rows = vec![
        Row {
            members: [0; 12],
            len: 0,
            against: [Matchup::default(); CLASSES],
        };
        CLASSES
    ]
    .into_boxed_slice();
    let columns: [usize; COMBOS] = std::array::from_fn(|id| {
        let index = class_index(id).expect("native combo ID");
        let row = &mut rows[index];
        row.members[usize::from(row.len)] = id as u16;
        row.len += 1;
        index
    });

    let table = equities();
    pool.install(|| {
        rows.par_iter_mut().for_each(|row| {
            // A suit permutation maps any member to the first and bijects all
            // legal opponents within each column. Only the row seat can be fixed.
            let hero = usize::from(row.members[0]);
            let copies = u32::from(row.len);
            for (other, &column) in columns.iter().enumerate() {
                let Some(wins) = table.wins(hero, other) else {
                    continue;
                };
                let losses = table.wins(other, hero).expect("same disjoint pair");
                let cell = &mut row.against[column];
                cell.pairs += copies;
                cell.wins += copies * wins;
                cell.ties += copies * (BOARDS - wins - losses);
                cell.losses += copies * losses;
            }
        })
    });
    rows
}

#[test]
fn suited_ace_counts_blockers_and_shared_suits() {
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let rows = matchups(&pool);
    let aks = &rows[1];
    assert_eq!(aks.combos().len(), 4);
    let aa = aks.against[0];
    assert_eq!(aa.pairs, 4 * 3);
    assert_eq!(aa.wins + aa.ties + aa.losses, aa.pairs * BOARDS);
    assert_eq!(aa.wins, rows[0].against[1].losses);
    let mirror = aks.against[1];
    assert_eq!(mirror.pairs, 4 * 3);
    assert_eq!(mirror.wins, mirror.losses);
    assert!(mirror.ties > 0);

    // AKs against QJs. Enumerating boards for AsKs vs QsJs and QhJh gives
    // the two win counts, with four matching and twelve distinct suit pairs.
    assert_eq!(aks.against[29].wins, 4 * 1_124_180 + 12 * 1_069_685);
}
