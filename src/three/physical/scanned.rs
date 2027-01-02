//! Exact three-seat play with ranks indexed by hand instead of private deal.
use super::{
    Board, Card, Cards, Estimate, Game, GameCost, Layout, Options, Runouts, Scan, Stats, Storage,
    TerminalPay, TrainCost, check,
    layout::Map,
    mass::Pool,
    profile::{Condition, Support},
    read::{Observe, Totals},
    terminal::{Leaf, Load},
};
use std::sync::atomic::AtomicBool;

/// An immutable game with shared final board strengths. No deal IDs or
/// private triple table. [Game::terminal_values] still prices every hand.
pub struct Scanned {
    runouts: Runouts,
    ends: Vec<TerminalPay>,
    mass: f64,
    load: Load,
}

impl Layout {
    pub(super) fn scan_cost(&self, workers: usize) -> Result<(GameCost, Load, usize), String> {
        let ranks = self.cards.runout_cost(workers)?;
        let mut leaves = 0;
        let mut boards = 0;
        for (i, b) in self.map.blocks.iter().enumerate() {
            if b.actor.is_some() {
                continue;
            }
            leaves += 1;
            let contested = self.map.tree.node(i).unwrap().live_mask().count_ones() > 1;
            // One scan per visible fold, unordered pair on a flop all-in,
            // or ordered final board after a turn or river decision.
            boards += match (b.len, contested) {
                (3, true) => ranks.final_boards,
                (4, true) => self.cards.boards(5),
                _ => self.cards.boards(b.len),
            };
        }
        let hands = self.cards.hands.iter().map(Vec::len).sum::<usize>();
        let load = Load {
            visits: boards as u64 * hands as u64,
            by_hand: true,
        };
        let tree = self.map.stats.geometry_bytes;
        let headers = size_of::<Game<Scanned>>() - size_of::<Map>() - size_of::<Runouts>();
        let retained_bytes =
            tree + headers + ranks.retained_bytes + leaves * size_of::<TerminalPay>();
        let build_bytes = (tree + ranks.build_bytes).max(retained_bytes + load.bytes(1));
        Ok((
            GameCost {
                ranks,
                retained_bytes,
                build_bytes,
                runout_work: 0,
            },
            load,
            leaves,
        ))
    }

    /// Quote the rank-scan solver before allocating ranks or training.
    /// [TrainCost::visits] counts hand slots across all terminal boards,
    /// including forced runouts. [Stats::visits] is still the dense equivalent.
    pub fn estimate_scanned(&self, o: Options) -> Result<Estimate, String> {
        self.estimate_scanned_for::<Scanned>(o).map(|(q, _)| q)
    }

    pub(super) fn estimate_scanned_for<T: Storage>(
        &self,
        o: Options,
    ) -> Result<(Estimate, u64), String> {
        let (mut game, load, _) = self.scan_cost(o.workers)?;
        game.retained_bytes += size_of::<Game<T>>() - size_of::<Game<Scanned>>();
        game.build_bytes = game.build_bytes.max(game.retained_bytes);
        let solve =
            TrainCost::measured_quote(&self.cards, &self.map, game.retained_bytes, load, o)?;
        Ok((Estimate { game, solve }, load.visits))
    }

    /// Retain one sorted list of hands per distinct final board. The
    /// immutable game and its construction must fit the supplied budget.
    pub fn compile_scanned(
        self,
        workers: usize,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Game<Scanned>, String> {
        check(cancel)?;
        let (cost, load, leaves) = self.scan_cost(workers)?;
        load.check()?;
        if !(1..=crate::MAX_SOLVE_MIB).contains(&memory_mib) || cost.build_bytes > memory_mib << 20
        {
            return Err(format!(
                "the public tree and ranked hands need {} MiB. Use 1–8192 MiB or narrow the ranges.",
                cost.build_bytes.div_ceil(1 << 20)
            ));
        }
        let runouts = self.cards.runouts(workers, memory_mib, cancel)?;
        let mass = population(&mut Pool::new(), &runouts.cards, 0, None, 0, |_, _| {});
        let mut map = self.map;
        let mut ends = Vec::with_capacity(leaves);
        for (i, b) in map.blocks.iter_mut().enumerate() {
            if b.actor.is_none() {
                check(cancel)?;
                b.first = ends.len();
                ends.push(TerminalPay::new(map.tree.node(i).unwrap())?);
            }
        }
        check(cancel)?;
        Ok(Game {
            map,
            retained_bytes: cost.retained_bytes,
            table: Scanned {
                runouts,
                ends,
                mass,
                load,
            },
        })
    }
}

impl Storage for Scanned {
    fn cards(&self) -> &Cards {
        self.runouts.cards()
    }
    fn mass(&self) -> f64 {
        self.mass
    }
}

impl Leaf for Scanned {
    fn work(&self, _: Stats) -> Load {
        self.load
    }

    fn leaf(
        &self,
        terminal: usize,
        board: Board,
        reach: [&[f64]; 3],
        out: [&mut [f64]; 3],
        scan: Option<&mut Scan>,
        cancel: &AtomicBool,
    ) -> Result<(), String> {
        self.runouts.price(
            &self.ends[terminal],
            board,
            scan.expect("one scan per worker"),
            reach,
            out,
            cancel,
        )
    }
}

fn mask(board: &[Card]) -> u64 {
    board.iter().fold(0, |m, &c| m | (1 << c))
}

// Condition on an exact board. Summing positive private-hand terms
// again for each card avoids subtracting two nearly equal populations.
fn population(
    pool: &mut Pool,
    cards: &Cards,
    blocked: u64,
    reach: Option<&[Vec<f64>; 3]>,
    seat: usize,
    mut visit: impl FnMut(usize, f64),
) -> f64 {
    pool.reset();
    let live = |[x, y]: [Card; 2]| blocked & ((1 << x) | (1 << y)) == 0;
    let weight = |s: usize, i: usize| match reach {
        Some(r) => r[s][i],
        None => f64::from(cards.hands[s][i].weight),
    };
    for s in [(seat + 1) % 3, (seat + 2) % 3] {
        for (i, h) in cards.hands[s].iter().enumerate() {
            if live(h.cards) {
                pool.add(s, h.cards, weight(s, i));
            }
        }
    }
    let mut total = 0.;
    for (i, h) in cards.hands[seat].iter().enumerate() {
        if live(h.cards) {
            let opposing = pool.opponents(seat, h.cards);
            total += weight(seat, i) * opposing;
            visit(i, opposing);
        }
    }
    total
}

impl Condition for Scanned {
    fn support(
        &self,
        seat: usize,
        board: &[Card],
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Support, String> {
        let mut pool = Pool::new();
        let blocked = mask(board);
        let mut possible = vec![false; reach[seat].len()];
        let mut opposing = vec![0.; possible.len()];
        let board_mass = population(&mut pool, self.cards(), blocked, initial, seat, |i, x| {
            possible[i] = x > 0.
        });
        check(cancel)?;
        population(
            &mut pool,
            self.cards(),
            blocked,
            Some(reach),
            seat,
            |i, x| opposing[i] = x,
        );
        check(cancel)?;
        Ok(Support {
            possible,
            opposing,
            board_mass,
        })
    }
}

impl Observe for Scanned {
    fn totals(
        &self,
        terminal: Option<usize>,
        b: Board,
        reach: &[Vec<f64>; 3],
        initial: Option<&[Vec<f64>; 3]>,
        cancel: &AtomicBool,
    ) -> Result<Totals, String> {
        let blocked = mask(b.cards());
        let mut scan = Scan::default();
        let mut count = |m, r| population(&mut scan.all, self.cards(), m, r, 0, |_, _| {});
        let prior = count(blocked, initial);
        let mass = count(blocked, Some(reach));
        let mut possible = 0u64;
        let mut weights = [0.; 52];
        let mut net = [0.; 3];
        if let Some(id) = terminal {
            if mass > 0. {
                let mut out = reach.each_ref().map(|r| vec![0.; r.len()]);
                self.runouts.price(
                    &self.ends[id],
                    b,
                    &mut scan,
                    reach.each_ref().map(Vec::as_slice),
                    out.each_mut().map(Vec::as_mut_slice),
                    cancel,
                )?;
                for s in 0..3 {
                    net[s] = out[s].iter().zip(&reach[s]).map(|(x, p)| x * p).sum();
                }
            }
        } else if prior > 0. {
            for (i, w) in weights.iter_mut().enumerate() {
                check(cancel)?;
                let bit = 1u64 << i;
                if blocked & bit == 0 && count(blocked | bit, initial) > 0. {
                    possible |= bit;
                    if mass > 0. {
                        *w = count(blocked | bit, Some(reach));
                    }
                }
            }
        }
        check(cancel)?;
        Ok(Totals {
            prior,
            mass,
            possible,
            weights,
            net,
        })
    }
}
