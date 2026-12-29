//! Reprice a frozen river policy in regular tournament prizes. Both players
//! keep their reported mixes in the profile. Each response changes only one
//! player's remaining free choices. This does not train a prize strategy.

use super::{AtomicBool, Mass, NodeReport, Plan, Solved, Tree, check, validate};
use crate::{
    icm::postflop::{
        Limits, Table,
        holdem::{Cache, Grid},
    },
    postflop::{Layout, NodeKind},
    river::Rake,
};
use chop_solver::{
    cells::Storage,
    equity::{COMBOS, combo_index},
    range::parse_range,
};
use std::cmp::Ordering::{Equal, Greater, Less};

/// Expected changes since **before** funding the pot, in the ladder's units.
/// The two seats' changes need not sum to zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    pub profile: f64,
    /// Best permitted continuation against the frozen opponent.
    pub best_response: f64,
}

impl Values {
    /// Conditional gain at this decision, subject to floating-point rounding.
    pub fn gain(self) -> f64 {
        self.best_response - self.profile
    }
}

/// See [super::Response] for reach, row order and action semantics.
pub type Response<'a> = super::Response<'a, Values>;

/// A complete frozen policy and terminal prices for one starting river.
pub struct Profile<'a> {
    layout: &'a Layout,
    reports: &'a [NodeReport],
    cache: Cache<'a>,
    pub(super) plan: Plan,
    unit: f64,
}

impl<'a> Profile<'a> {
    /// Bind opening reports in layout order. Supply their original layout
    /// and rake setting. Reports identify actions, hands, weights and mixes,
    /// but carry no board ID. Only the caller knows their source. Derived
    /// reaches and EVs are ignored, including on zero-frequency branches.
    /// If Compact rescaled tiny weights internally, use [Layout::new] on
    /// the original spot so the layout matches the reported weights.
    ///
    /// Limits govern the shared settlement cache. The river walk is bounded
    /// by 64 decisions, 11 levels and 1081 hands per seat, with one live
    /// path and no hand-pair matrix. Cancellation and unrepresentable
    /// weights or prize products return errors. Run off the UI thread.
    pub fn new(
        layout: &'a Layout,
        reports: &'a [NodeReport],
        table: &'a Table,
        grid: Grid,
        rake: Rake,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        check(cancel)?;
        if layout.board().len() != 5 {
            return Err("Prize responses require a starting river.".into());
        }
        validate_reports(layout, reports, cancel)?;
        // Scale before multiplying by reach or the walk's 2^900 joint scale.
        let pool: f64 = table.baseline().iter().map(|p| p.expected_prize).sum();
        let unit = if pool == 0. {
            1.
        } else {
            2f64.powi(pool.log2().floor() as i32)
        };
        let cache = table
            .holdem_cache(layout, grid, rake, limits, cancel)?
            .ok_or("river response cancelled")?;
        let spot = layout.tree().spot();
        let plan = Plan::from_board(layout.board(), [&spot.oop_range, &spot.ip_range])?;
        check(cancel)?;
        Ok(Self {
            plan,
            layout,
            reports,
            cache,
            unit,
        })
    }

    /// Reuse ranks and settlements for this decision index in the bound layout.
    /// Aggregates condition on the public line. Individual hands need only
    /// compatible opponent reach.
    pub fn response(&self, index: usize, cancel: &AtomicBool) -> Result<Response<'a>, String> {
        self.at(self.layout.tree(), self.reports, index, cancel)
    }

    fn at<'b>(
        &self,
        tree: &'b Tree,
        reports: &'b [NodeReport],
        index: usize,
        cancel: &AtomicBool,
    ) -> Result<Response<'b>, String> {
        check(cancel)?;
        let finish = |v: super::Values| {
            Ok(Values {
                profile: product(v.profile, self.unit)?,
                best_response: product(v.best_response, self.unit)?,
            })
        };
        Ok(tree
            .evaluate(reports, index, cancel, None, Some(self), finish)?
            .0)
    }

    pub(super) fn payoffs(&self, index: usize, column: usize) -> Result<[Pay; 2], String> {
        let parent = self.layout.starting_nodes()[index];
        let NodeKind::Decision { actions, .. } = &self.layout.nodes()[parent].kind else {
            return Err("Expected a river decision.".into());
        };
        let child = actions[column].child;
        let price = |order| -> Result<[f64; 2], String> {
            let seats = self
                .cache
                .get(child, order)
                .ok_or("Missing river settlement.")?;
            Ok([
                product(seats[0].change, 1. / self.unit)?,
                product(seats[1].change, 1. / self.unit)?,
            ])
        };
        let (win, tie, loss) = (price(Greater)?, price(Equal)?, price(Less)?);
        // Cache order is OOP-relative. A fold returns the same row for all three.
        Ok([
            Pay([win[0], tie[0], loss[0]]),
            Pay([loss[1], tie[1], win[1]]),
        ])
    }
}

fn validate_reports(
    layout: &Layout,
    reports: &[NodeReport],
    cancel: &AtomicBool,
) -> Result<(), String> {
    let tree = layout.tree();
    if reports.len() != tree.decisions().len() {
        return Err("Supply all river decisions in layout order.".into());
    }
    for (d, report) in tree.decisions().iter().zip(reports) {
        check(cancel)?;
        if report.player != d.player
            || report.line != d.line
            || !report
                .actions
                .iter()
                .eq(d.choices.iter().map(|c| &c.action))
            || report.combos.len() != layout.ranges()[d.player].len()
            || report.combos.iter().any(|h| h.cards.len() != 4)
        {
            return Err(format!(
                "River report {} does not match this layout.",
                d.index
            ));
        }
        let hands = layout.ranges()[d.player];
        validate(d, report, hands).map_err(|_| format!(
            "Check report {} hand order, weights and mixes. Use the layout from the original spot.",
            d.index
        ))?;
        // The last matching lock determines the whole mix, even off-path.
        let mut checked = [false; COMBOS];
        for rule in tree.spot().locks.iter().rev().filter(|l| l.line == d.line) {
            let mut selected = [rule.hands.is_none(); COMBOS];
            if let Some(text) = &rule.hands {
                for h in parse_range(text, layout.board())? {
                    let [a, b] = h.cards;
                    selected[combo_index(a, b)] = true;
                }
            }
            let total: f32 = rule.strategy.values().sum();
            for (i, (h, row)) in hands.iter().zip(&report.combos).enumerate() {
                let [a, b] = h.cards;
                if selected[combo_index(a, b)] && !checked[i] {
                    checked[i] = true;
                    if d.choices.iter().any(|c| {
                        row.strategy[c.column]
                            != rule.strategy.get(&c.key).copied().unwrap_or(0.) / total
                    }) {
                        return Err(format!("River report {} violates a locked mix.", d.index));
                    }
                }
            }
        }
    }

    Ok(())
}

#[derive(Clone, Copy)]
pub(super) struct Pay([f64; 3]);

impl Pay {
    pub(super) fn value(self, m: &Mass) -> Result<f64, String> {
        let [win, tie, loss] = self.0;
        Ok(product(m.win, win)? + product(m.tie, tie)? + product(m.loss, loss)?)
    }
}

pub(super) fn product(a: f64, b: f64) -> Result<f64, String> {
    let v = a * b;
    if a != 0. && b != 0. && !v.is_normal() {
        return Err("Rescale prizes or use less extreme river weights.".into());
    }
    Ok(v)
}

impl Solved {
    /// Reprice one Native or Compact river decision, including reopened solves.
    /// Navigation solves are unraked. This retains the reported policy and
    /// rebuilds only the betting template and its regular-prize settlements.
    /// See [Profile::new] for limits and [Values] for units.
    ///
    /// ```
    /// use wsolver::{navigation::Tree, icm::postflop::{Table, holdem::{Grid, OddTick}}};
    /// let game = Tree::new(wsolver::from_json(wsolver::DEMO.as_bytes())?)?.solve()?;
    /// let table = Table::new(&[35, 40, 20], &[5, 5, 0], &[60., 40.])?;
    /// let grid = Grid { ticks_per_bb: 1, odd_tick: OddTick::Oop };
    /// let d = game.tree().decision(&["bet:10"])?;
    /// let r = game.river_prize_response(d.index, &table, grid, Default::default(), &false.into())?;
    /// let prices = r.actions(0).unwrap().prices.unwrap();
    /// let call = prices[d.choice("call")?.column].profile;
    /// let fold = prices[d.choice("fold")?.column].profile;
    /// println!("Call minus fold against this betting range = {} prize units", call - fold);
    /// # Ok::<(), String>(())
    /// ```
    pub fn river_prize_response(
        &self,
        index: usize,
        table: &Table,
        grid: Grid,
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<Response<'_>, String> {
        check(cancel)?;
        self.require_free_frequency()?;
        if self.tree().decisions().get(index).is_none() {
            return Err("unknown decision index".into());
        }
        if chop_solver::cards::parse_board(&self.tree().spot().board)?.len() != 5 {
            return Err("Prize responses require a starting river.".into());
        }
        let mut spot = self.tree().spot().clone();
        // Layout uses f32 betting templates even for Native i16 regret storage.
        spot.storage = Storage::F32;
        let layout = Layout::new(spot)?;
        let reports = &self.solution().nodes;
        let profile = Profile::new(
            &layout,
            reports,
            table,
            grid,
            Rake::default(),
            limits,
            cancel,
        )?;
        profile.at(self.tree(), reports, index, cancel)
    }
}
