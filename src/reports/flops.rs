//! Hold’em flop chance before any public cards or betting, with no dead cards.
//! Each disjoint pair of hands allows C(48,3) flops. Use [strategy] for
//! independent solves on selected boards.

mod count;
pub mod strategy;

use chop_solver::{
    cards::{Card, rank, suit},
    equity::COMBOS,
    range::parse_range,
};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pairing {
    Unpaired,
    Pair,
    Trips,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suits {
    Rainbow,
    TwoTone,
    Monotone,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flop {
    /// Ascending card numbers, rank * 4 + suit (clubs, diamonds, hearts, spades).
    pub cards: [Card; 3],
    /// Sum of compatible private weight products after removing these cards.
    pub mass: f64,
    /// mass / (catalog mass × 17,296). Impossible boards remain at zero.
    pub probability: f64,
    pub pairing: Pairing,
    pub suits: Suits,
    /// Deuce = 0 through ace = 12.
    pub high_rank: u8,
    /// Most distinct flop ranks in any five-rank straight, including A2345.
    pub connected: u8,
}

impl Flop {
    fn new(cards: [Card; 3], mass: f64, denominator: f64) -> Self {
        let [a, b, c] = cards.map(rank);
        let ranks = (1u16 << a) | (1 << b) | (1 << c);
        let pairing = match ranks.count_ones() {
            1 => Pairing::Trips,
            2 => Pairing::Pair,
            _ => Pairing::Unpaired,
        };
        let [x, y, z] = cards.map(suit);
        let suits = if x == y && y == z {
            Suits::Monotone
        } else if x == y || y == z || x == z {
            Suits::TwoTone
        } else {
            Suits::Rainbow
        };
        let mut connected = (ranks & 0x100f).count_ones(); // Ace through five.
        for start in 0..9 {
            connected = connected.max((ranks & (31 << start)).count_ones());
        }
        Self {
            cards,
            mass,
            probability: mass / denominator,
            pairing,
            suits,
            high_rank: c,
            connected: connected as u8,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Catalog {
    /// Number of disjoint, positive-weight deals before the flop.
    pub deals: usize,
    /// Sum of their weight products.
    pub mass: f64,
    /// All 22,100 physical boards, ordered by highest card, then middle, then lowest.
    pub boards: Vec<Flop>,
    symmetries: Vec<[u8; 4]>,
}

impl Catalog {
    /// Filter physical boards before any grouping, even for suit-specific filters.
    pub fn select(&self, keep: impl Fn(&Flop) -> bool) -> Selection<'_> {
        Selection::new(
            self.boards.iter().filter(|f| keep(f)).collect(),
            &self.symmetries,
        )
    }
}

#[derive(Debug)]
pub struct Selection<'a> {
    /// Selected physical boards, including impossible ones.
    pub boards: Vec<&'a Flop>,
    /// Unconditional share of all deals and flops in this selection.
    pub coverage: f64,
    symmetries: &'a [[u8; 4]],
}

impl<'a> Selection<'a> {
    fn new(boards: Vec<&'a Flop>, symmetries: &'a [[u8; 4]]) -> Self {
        // Compensate for rounding when adding thousands of probabilities.
        let mut coverage = 0.;
        let mut error = 0.;
        for f in &boards {
            let term = f.probability - error;
            let next = coverage + term;
            error = (next - coverage) - term;
            coverage = next;
        }
        Self {
            boards,
            coverage,
            symmetries,
        }
    }

    /// Positive-probability boards with weights conditional on this filter.
    /// An empty or entirely blocked selection yields no rows.
    pub fn conditional(&self) -> impl Iterator<Item = (&'a Flop, f64)> + '_ {
        self.boards
            .iter()
            .copied()
            .filter(|f| f.probability > 0.)
            .map(|f| (f, f.probability / self.coverage))
    }

    /// Group only under suit permutations preserving both original ranges.
    /// Each group retains its selected members and unconditional coverage.
    /// Use physical rows directly if other constraints (e.g. locks) break symmetry.
    pub fn groups(&self) -> Vec<Self> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for &f in &self.boards {
            let mut key = f.cards;
            for p in self.symmetries {
                let mut mapped = f.cards.map(|card| permute(card, p));
                mapped.sort_unstable();
                key = key.min(mapped);
            }
            groups.entry(key).or_default().push(f);
        }
        groups
            .into_values()
            .map(|rows| Self::new(rows, self.symmetries))
            .collect()
    }
}

fn permute(c: Card, p: &[u8; 4]) -> Card {
    rank(c) * 4 + p[suit(c) as usize]
}

struct Hand {
    cards: [Card; 2],
    mask: u64,
    weight: f64,
}

impl Hand {
    // The parser and the built-in charts both supply distinct physical
    // hands. Keep even the smallest positive f32 weight in the counter.
    fn new(cards: [Card; 2], weight: f64) -> Result<Self, String> {
        if !(f64::from(f32::from_bits(1))..=1.).contains(&weight) {
            return Err("Hand weight outside the supported counting range.".into());
        }
        let [a, b] = cards;
        Ok(Self {
            cards,
            weight,
            mask: (1u64 << a) | (1u64 << b),
        })
    }
}

fn symmetries(ranges: &[Vec<Hand>; 2]) -> Vec<[u8; 4]> {
    let mut permutations = Vec::new();
    for code in 0..256 {
        let p: [u8; 4] = std::array::from_fn(|i| ((code >> (2 * i)) & 3) as u8);
        if p.iter().fold(0, |seen, s| seen | (1 << s)) == 15 {
            permutations.push(p);
        }
    }
    for range in ranges {
        let mut weights = [[0_f64; 52]; 52];
        for hand in range {
            let [a, b] = hand.cards.map(usize::from);
            weights[a][b] = hand.weight;
            weights[b][a] = hand.weight;
        }
        // A permutation is bijective. Preserving all positive entries
        // exactly also preserves every absent or zero-weight hand.
        permutations.retain(|p| {
            range.iter().all(|hand| {
                let [a, b] = hand.cards.map(|c| permute(c, p) as usize);
                weights[a][b] == hand.weight
            })
        });
    }
    permutations
}

/// All physical flops, conditional on one ordered heads-up cash line.
pub struct CashFlops {
    /// Preflop leaf in the built-in HU20 chart.
    pub node: usize,
    /// P(line), before observing any board.
    pub preflop_probability: f64,
    /// Flop probabilities sum to one, including boards with no saved solution.
    pub catalog: Catalog,
}

/// Use the full average policy for one of [crate::table::heads_up::cash::LINES].
/// Each private deal has 17,296 possible physical flops. The board weight here
/// is P(board | line), not the chart's P(line | board). No postflop solve.
/// Run on a worker, as opening the chart can expand the equity table.
pub fn cash_flops(
    line: &[(usize, crate::table::Action)],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<CashFlops>, String> {
    use crate::table::heads_up::{cash, class_index};
    use chop_solver::equity::combo_cards;

    let Some(reach) = cash::reach(line, cancel)? else {
        return Ok(None);
    };
    let mut hands = [Vec::with_capacity(COMBOS), Vec::with_capacity(COMBOS)];
    for id in 0..COMBOS {
        let class = class_index(id).expect("deck combo");
        for (seat, factors) in hands.iter_mut().zip(&reach.factors) {
            let weight = factors[class];
            if weight != 0. {
                seat.push(Hand::new(combo_cards(id), weight)?);
            }
        }
    }
    let Some(catalog) = catalog(hands, threads, cancel)? else {
        return Ok(None);
    };
    // Each button combo has C(50,2) disjoint big blind combos.
    let prior = catalog.mass / (COMBOS * 1225) as f64;
    if !reach.probability.is_normal() || (prior - reach.probability).abs() > 1e-11 * prior {
        return Err("Private hand weights disagree with the preflop chart.".into());
    }
    Ok(Some(CashFlops {
        node: reach.node,
        preflop_probability: reach.probability,
        catalog,
    }))
}

/// Enumerate flop chance using the standard range parser (1 MiB combined).
/// Counts are exact for the parsed f32 weights, then rounded to f64 for reporting.
/// The private pool accepts 1–64 workers, with at most eight counting tasks.
/// Cancellation returns Ok(None), never a partial catalog.
pub fn calculate(
    ranges: [&str; 2],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Catalog>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    if ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
        return Err("Flop ranges exceed 1 MiB.".into());
    }
    let parse = |seat: usize, text: &str| {
        let hands = parse_range(text, &[]).map_err(|e| format!("Seat {seat}: {e}"))?;
        if hands.is_empty() {
            return Err(format!("Seat {seat}: no positive-weight hands."));
        }
        hands
            .into_iter()
            .map(|h| Hand::new(h.cards, f64::from(h.weight)))
            .collect::<Result<Vec<_>, String>>()
    };
    catalog(
        [parse(1, ranges[0])?, parse(2, ranges[1])?],
        threads,
        cancel,
    )
}

fn catalog(
    hands: [Vec<Hand>; 2],
    threads: usize,
    cancel: &AtomicBool,
) -> Result<Option<Catalog>, String> {
    if hands
        .iter()
        .any(|seat| seat.is_empty() || seat.len() > COMBOS)
    {
        return Err("Each seat needs 1 to 1326 weighted hands.".into());
    }
    let mut cards = Vec::with_capacity(count::FLOPS);
    for c in 2..52 {
        for b in 1..c {
            for a in 0..b {
                cards.push([a, b, c]);
            }
        }
    }
    let Some(counts) = count::count(&hands, &cards, threads, cancel)? else {
        return Ok(None);
    };
    let denominator = counts.mass * 17_296.;
    let boards = cards
        .into_iter()
        .zip(counts.live)
        .map(|(cards, mass)| Flop::new(cards, mass, denominator))
        .collect();
    let catalog = Catalog {
        deals: counts.deals,
        mass: counts.mass,
        boards,
        symmetries: symmetries(&hands),
    };
    Ok((!cancel.load(Ordering::Relaxed)).then_some(catalog))
}

#[test]
fn tiny_deal_survives_blocking_both_unit_hands() {
    let cancel = AtomicBool::new(false);
    let ranges = ["AsAd,KhKc:1e-45", "AsAh,TsTd:1e-45"];
    let catalog = calculate(ranges, 2, &cancel).unwrap().unwrap();
    assert_eq!(catalog.deals, 3);
    let ace = chop_solver::cards::parse_card("As").unwrap();
    let selected = catalog.select(|f| f.cards.contains(&ace));
    let tiny = f64::from(f32::from_bits(1));
    assert_eq!(selected.boards.len(), 1275);
    assert_eq!(selected.conditional().count(), 1081);
    for (f, p) in selected.conditional() {
        assert_eq!(f.mass, tiny * tiny);
        assert!((p - 1. / 1081.).abs() < 1e-18);
    }
}
