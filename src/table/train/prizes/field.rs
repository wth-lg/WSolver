use super::{MAX_FIELD, Node, Prizes, Settlement};
use crate::table::streets;

/// One hand of a regular tournament. Seats in clockwise table order come
/// first, followed by distinct outside players in the supplied order.
/// Outside players keep their stacks and have no cards, posts or actions.
/// Only this hand can cause eliminations. No rake, bounties or concurrent play.
///
/// To train on selected boards, pass the field to
/// [Plan::solve_field](crate::table::train::streets::Plan::solve_field).
/// For a single outcome, replay the actual bets and supply final strengths.
///
/// ```
/// use wsolver::table::{Action::*, Game, Menu, Tree, train::TournamentField};
/// let game = Game {
///     stacks: vec![8, 4, 4, 6], button: 0, small_blind: 1, big_blind: 2, ante: 0,
///     raises: vec![Menu { to: vec![6], all_in: false }], allow_limps: true,
/// };
/// let tree = Tree::new(&game, 1000)?;
/// let leaf = tree.replay(&[(3, RaiseTo(6)), (0, Call), (1, Call), (2, Call)])?;
/// let field = TournamentField::new(&game.stacks, &[9], &[60., 30., 8., 2.])?;
/// let result = field.settle(leaf, &[4, 3, 1, 2])?;
/// assert_eq!(result.stacks, [22, 0, 0, 0, 9]);
/// assert_eq!(&result.gross[1..4], &[1., 1., 8.]);
/// assert!((result.gross[4] - 1200. / 31.).abs() < 1e-10);
/// # Ok::<(), String>(())
/// ```
#[derive(Debug)]
pub struct TournamentField {
    dealt: usize,
    payouts: Vec<f64>,
    pub(in crate::table::train) prices: Prizes,
}

/// One settled outcome in field order. Chip amounts use integer table ticks.
/// The prize columns use the units of the supplied ladder.
#[derive(Debug, PartialEq)]
pub struct FieldSettlement {
    /// Total paid into the pot including forced bets. Zero outside.
    pub committed: Vec<u32>,
    /// Pot awards including uncalled returns. Zero outside.
    pub received: Vec<u64>,
    /// Table seat and amount returned without contest, if any.
    pub uncalled: Option<(usize, u32)>,
    /// Starting stack less committed plus received.
    pub stacks: Vec<u64>,
    /// Expected prizes before forced bets.
    pub baseline: Vec<f64>,
    /// Expected prizes after the hand, including places awarded on elimination.
    pub gross: Vec<f64>,
    /// Gross minus baseline, computed before adding the guaranteed floor.
    pub changes: Vec<f64>,
}

impl TournamentField {
    /// Supply 2–6 dealt stacks **before** antes and blinds, then any other
    /// positive stacks, up to ten players in total. Include folded seats at
    /// the table. Seat numbers are implicit and cannot overlap the outside rows.
    ///
    /// Prizes are finite, nonnegative and nonincreasing, at most 1e300 each.
    /// A positive prize spread per chip must be normal. Omitted trailing
    /// places pay zero. For K equal tickets supply K ones.
    /// Each resulting gross value then measures expected tickets (qualification
    /// probability under a fair draw for tied places).
    pub fn new(table: &[u32], outside: &[u32], payouts: &[f64]) -> Result<Self, String> {
        if !(2..=6).contains(&table.len()) || outside.len() > MAX_FIELD - table.len() {
            return Err("Supply 2–6 table seats and at most ten players in total.".into());
        }
        let stacks = [table, outside].concat();
        let prices = Prizes::for_streets(&stacks, payouts)?;
        let mut payouts = payouts.to_vec();
        payouts.resize(stacks.len(), 0.);
        Ok(Self {
            dealt: table.len(),
            payouts,
            prices,
        })
    }

    /// All starting stacks in field order. The first [Self::dealt] are at the table.
    pub fn stacks(&self) -> &[u32] {
        &self.prices.stacks
    }

    /// Number of dealt seats, including anyone who folds.
    pub fn dealt(&self) -> usize {
        self.dealt
    }

    /// Gross awards by finishing place, including trailing zeros.
    pub fn payouts(&self) -> &[f64] {
        &self.payouts
    }

    /// Expected prizes before posting, in field order.
    pub fn baseline(&self) -> Vec<f64> {
        self.prices.baseline()
    }

    pub(in crate::table::train) fn check_table(&self, stacks: &[u32]) -> Result<(), String> {
        if self.stacks()[..self.dealt] != *stacks {
            return Err("Match the field's seat order and stacks before antes and blinds.".into());
        }
        Ok(())
    }

    /// Settle a terminal of the preflop tree with one strength per dealt
    /// seat, higher wins. Folded strengths are ignored. Larger starting
    /// stacks rank higher among simultaneous busts. Equal stacks share the
    /// corresponding prizes. Exact ICM prices every survivor together.
    pub fn settle<T: Ord>(
        &self,
        node: Node<'_>,
        strengths: &[T],
    ) -> Result<FieldSettlement, String> {
        self.check_table(&node.tree.stacks)?;
        let paid = node.settle(strengths)?;
        let committed = node
            .bets()
            .iter()
            .map(|&bet| bet + node.tree.ante)
            .collect();
        self.ledger(committed, paid)
    }

    /// Like [Self::settle] for a terminal index in the given street tree.
    /// The tree supplies all commitments, including any replayed preflop line.
    pub fn settle_street<T: Ord>(
        &self,
        tree: &streets::Tree,
        index: usize,
        strengths: &[T],
    ) -> Result<FieldSettlement, String> {
        self.check_table(&tree.stacks)?;
        let node = tree.node(index).ok_or("Unknown street node.")?;
        self.ledger(node.committed().to_vec(), node.settle(strengths)?)
    }

    fn ledger(&self, mut committed: Vec<u32>, paid: Settlement) -> Result<FieldSettlement, String> {
        let net = &paid.net[..self.dealt];
        let n = self.stacks().len();
        let mut received = paid.payouts[..self.dealt].to_vec();
        committed.resize(n, 0);
        received.resize(n, 0);
        let stacks = self
            .stacks()
            .iter()
            .enumerate()
            .map(|(i, &s)| u64::from(s - committed[i]) + received[i])
            .collect();
        let after = self.prices.after(net)?;
        let gross = after[..n].iter().map(|v| v + self.prices.floor).collect();
        let changes = match self.prices.rate() {
            Some(rate) => (0..n)
                .map(|i| net.get(i).copied().unwrap_or(0) as f64 * rate)
                .collect(),
            None => after
                .iter()
                .zip(&self.prices.before)
                .map(|(a, b)| a - b)
                .collect(),
        };
        Ok(FieldSettlement {
            committed,
            received,
            uncalled: paid.uncalled,
            stacks,
            baseline: self.baseline(),
            gross,
            changes,
        })
    }
}
