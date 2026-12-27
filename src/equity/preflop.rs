//! Exact heads-up Hold’em showdown equity before any board cards are known.
use super::{Equity, Outcome, parse_hands, summarize};
use chop_solver::equity::{BOARDS, combo_index, equities};
use rayon::prelude::*;

#[derive(Debug)]
pub struct Report {
    /// The usual player, class and combo reports. The board is empty and the
    /// table requires zero new seven-card evaluations.
    pub equity: Equity,
    /// Ordered, disjoint pairs of live combos, before applying weights.
    pub pairs: usize,
    /// Sum of the products of the two weights over those pairs.
    pub deal_mass: f64,
}

/// Compare two starting ranges using the local all-in table. Each legal pair
/// covers all C(48, 5) boards. Later tokens replace earlier combo weights.
/// Runs synchronously in a private pool with 1–64 threads.
pub fn calculate(ranges: [&str; 2], threads: usize) -> Result<Report, String> {
    if ranges[0].len() + ranges[1].len() > crate::MAX_INPUT_BYTES {
        return Err("equity input exceeds 1 MiB".into());
    }
    let hands = parse_hands(ranges, &[])?;
    let [first, second] = [0, 1].map(|seat| {
        hands
            .iter()
            .enumerate()
            .filter_map(|(row, hand)| {
                let [a, b] = hand.cards;
                let weight = hand.weights[seat];
                (weight > 0.).then(|| (row, combo_index(a, b), weight))
            })
            .collect::<Vec<_>>()
    });
    let pool = crate::pool(threads, &mut None)?;
    let table = equities();
    // At most 1,326 combos per seat. Fixed chunks and ordered merging keep
    // floating-point sums independent of the number of workers.
    let chunks: Vec<_> = pool.install(|| {
        first
            .par_chunks(32)
            .map(|chunk| {
                let mut counts = vec![[Outcome::default(); 2]; hands.len()];
                let mut pairs = 0;
                let mut mass = 0.;
                for &(i, h, w) in chunk {
                    for &(j, g, v) in &second {
                        let (Some(wins), Some(losses)) = (table.wins(h, g), table.wins(g, h))
                        else {
                            continue;
                        };
                        let weight = w * v;
                        let win = weight * f64::from(wins);
                        let loss = weight * f64::from(losses);
                        let tie = weight * f64::from(BOARDS - wins - losses);
                        counts[i][0].add(Outcome { win, tie, loss });
                        counts[j][1].add(Outcome {
                            win: loss,
                            tie,
                            loss: win,
                        });
                        pairs += 1;
                        mass += weight;
                    }
                }
                (counts, pairs, mass)
            })
            .collect()
    });
    let mut counts = vec![[Outcome::default(); 2]; hands.len()];
    let mut pairs = 0;
    let mut deal_mass = 0.;
    for (chunk, n, mass) in chunks {
        pairs += n;
        deal_mass += mass;
        for (dst, src) in counts.iter_mut().zip(chunk) {
            dst[0].add(src[0]);
            dst[1].add(src[1]);
        }
    }
    if pairs == 0 {
        return Err("no pair of starting hands can be dealt together".into());
    }
    Ok(Report {
        equity: Equity {
            board: Vec::new(),
            players: [0, 1].map(|side| summarize(&hands, &counts, side)),
            evaluations: 0,
        },
        pairs,
        deal_mass,
    })
}

#[test]
fn weighted_deals_exclude_blocked_hands() {
    let report = calculate(
        [
            "AsAh:0.125,AsAh:0.5,KhKd,AcKc:0.25,AsKd,QsQh:0,AhAd:0.75",
            "AsAd:0.75,KdKc:0.5",
        ],
        2,
    )
    .unwrap();
    // The four remaining matchups weigh 4, 6, 12 and 3 sixteenths.
    assert_eq!(report.pairs, 4);
    assert_eq!(report.deal_mass, 25. / 16.);
    let [first, second] = report.equity.players;
    assert_eq!(first.combos.len(), 4);
    assert_eq!(first.classes[0].reach, 10. / 25.);
    assert_eq!(second.classes[0].reach, 15. / 25.);
    assert_eq!(first.overall.win, second.overall.loss);
}
