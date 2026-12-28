use super::{Board, Method, Outcome, Progress, Rake, RakedProgress, Trainer};
use chop_solver::{
    cards::card_name,
    solve::{ComboReport, NodeReport},
    tree::Action,
};
use std::sync::atomic::AtomicBool;

/// One complete measurement, including all decisions on the starting street.
#[derive(Debug)]
pub struct ReportedOutcome<P = Progress> {
    pub outcome: Outcome<P>,
    /// Indexed by `outcome.layout.tree().decisions()`, in legal action order.
    /// Combo order matches `layout.ranges()[player]`. Weight is the original
    /// parsed weight, reach includes that weight and only this seat's actions.
    /// Opponent reach is the fraction of their starting weight before blockers.
    ///
    /// EV is net chips from the spot start against compatible opponents on
    /// the average profile. It is absent when none reach the line. A zero
    /// probability action can still be valued. Exclude zero-reach hands from
    /// aggregates even when their counterfactual values are available.
    pub nodes: Vec<NodeReport>,
}

pub(super) struct Reports {
    pub(super) completed: Vec<NodeReport>,
    pub(super) pending: Vec<NodeReport>,
    mass: Vec<f32>,
}

impl super::Layout {
    pub(super) fn with_reports(&self, base: usize, result: usize) -> usize {
        let widths = self.ranges().map(<[_]>::len);
        let scratch = size_of::<Reports>() + widths[0].max(widths[1]) * size_of::<f32>();
        base.saturating_add(scratch + 2 * result)
    }

    // One owned street, also used to budget independent navigable results.
    pub(super) fn report_bytes(&self) -> usize {
        let widths = self.ranges().map(<[_]>::len);
        let mut bytes = 0;
        for d in self.tree().decisions() {
            let actions = d.choices.len();
            // Each hand has a four-byte ASCII name and two action vectors.
            let combo = size_of::<ComboReport>()
                + 4
                + actions * (size_of::<f32>() + size_of::<Option<f32>>());
            bytes += size_of::<NodeReport>()
                + actions * size_of::<Action>()
                + size_of_val(d.line.as_slice())
                + d.line.iter().map(String::len).sum::<usize>()
                + widths[d.player] * combo;
        }
        bytes
    }
}

impl Trainer {
    /// Standard run including two snapshots and compatible-mass scratch.
    /// Use [Self::estimated_bytes_for] for a predictive run.
    /// Same exclusions as [Self::estimated_bytes].
    pub fn estimated_bytes_with_reports(&self) -> usize {
        self.layout
            .with_reports(self.estimated_bytes, self.report_bytes())
    }

    pub(super) fn report_bytes(&self) -> usize {
        self.layout.report_bytes()
    }

    /// Like [Self::run], with opening-street reports from the last completed
    /// measurement. Checks the combined budget before allocating either snapshot.
    /// Returns an error if restoring the input scale would turn a positive
    /// reach into zero in the f32 report. Rescale the input range in that case.
    pub fn run_with_reports(
        self,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        mut notify: impl FnMut(Progress),
    ) -> Result<ReportedOutcome, String> {
        let report = self.run_raked_with_reports(Rake::default(), method, cancel, |p| {
            notify(Progress::unraked(p))
        })?;
        Ok(ReportedOutcome {
            outcome: report.outcome.unraked(),
            nodes: report.nodes,
        })
    }

    /// [Self::run_guarded] with the opening-street reports of [Self::run_with_reports].
    /// Skipped checks publish nothing. At a deadline both seats' reports,
    /// root policy and progress come from the same last full check.
    pub fn run_guarded_with_reports(
        mut self,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<ReportedOutcome, String> {
        self.guarded = true;
        self.run_with_reports(method, cancel, notify)
    }

    /// Like [Self::run_raked], including starting-street strategies and
    /// after-rake action EVs from the same completed measurement.
    /// Uses the same memory budget and reach limits as [Self::run_with_reports].
    pub fn run_raked_with_reports(
        mut self,
        rake: Rake,
        method: impl Into<Method>,
        cancel: &AtomicBool,
        notify: impl FnMut(RakedProgress),
    ) -> Result<ReportedOutcome<RakedProgress>, String> {
        self.rake = rake;
        let method = method.into();
        let mut reports = self.prepare_reports(method, cancel)?;
        let outcome = self.run_inner(method, cancel, notify, Some(Output::Street(&mut reports)))?;
        Ok(ReportedOutcome {
            outcome,
            nodes: reports.completed,
        })
    }

    pub(super) fn prepare_reports(
        &mut self,
        method: Method,
        cancel: &AtomicBool,
    ) -> Result<Reports, String> {
        self.prepare_run(method, true, cancel)?;
        Ok(Reports {
            completed: self.snapshot(cancel)?,
            pending: self.snapshot(cancel)?,
            mass: vec![0.; self.initial[0].len().max(self.initial[1].len())],
        })
    }

    fn snapshot(&self, cancel: &AtomicBool) -> Result<Vec<NodeReport>, String> {
        let decisions = self.layout.tree().decisions();
        let mut nodes = Vec::with_capacity(decisions.len());
        for d in decisions {
            self.clock.check(cancel)?;
            let player = d.player;
            let count = d.choices.len();
            let combos = self.layout.ranges()[player]
                .iter()
                .enumerate()
                .map(|(i, h)| ComboReport {
                    cards: h.cards.map(card_name).concat(),
                    weight: self.initial[player][i],
                    reach: 0.,
                    strategy: vec![1.; count],
                    ev: vec![None; count],
                })
                .collect();
            nodes.push(NodeReport {
                player,
                line: d.line.clone(),
                actions: d.choices.iter().map(|c| c.action).collect(),
                opponent_reach: 0.,
                combos,
            });
        }
        Ok(nodes)
    }
}

pub(super) enum Output<'a> {
    Street(&'a mut Reports),
    Hand(&'a mut super::continuation::Probe),
}

impl Output<'_> {
    pub(super) fn commit(&mut self) {
        match self {
            Self::Street(r) => std::mem::swap(&mut r.completed, &mut r.pending),
            Self::Hand(p) => p.commit(),
        }
    }
}

pub(super) struct Capture<'a> {
    pub reports: &'a mut Reports,
    pub ids: &'a [usize],
    pub initial: &'a [Vec<f32>; 2],
}

impl Capture<'_> {
    // The profile pass has already summed every future board and applied
    // chance denominators. Only compatible opponent reach remains to divide out.
    pub(super) fn record(
        &mut self,
        id: usize,
        reach: [&[f32]; 2],
        policy: &[f32],
        values: &[f32],
        board: &Board,
    ) -> Result<(), &'static str> {
        let index = self.ids.binary_search(&id).expect("starting decision");
        let node = &mut self.reports.pending[index];
        let hero = node.player;
        let opp = 1 - hero;
        let n = node.combos.len();
        let mass = &mut self.reports.mass[..n];
        board.compatible(hero, reach[opp], mass)?;
        let total = |row: &[f32]| row.iter().copied().map(f64::from).sum::<f64>();
        node.opponent_reach = (total(reach[opp]) / total(&self.initial[opp])) as f32;
        for (i, hand) in node.combos.iter_mut().enumerate() {
            let fraction = f64::from(reach[hero][i]) / f64::from(self.initial[hero][i]);
            hand.reach = (fraction * f64::from(hand.weight)) as f32;
            if fraction > 0. && hand.reach == 0. {
                return Err("report reach is too small for f32, rescale the range");
            }
            for a in 0..node.actions.len() {
                let j = a * n + i;
                if !policy.is_empty() {
                    hand.strategy[a] = policy[j];
                }
                hand.ev[a] = if mass[i] > 0. {
                    let ev = values[j] / mass[i];
                    if !ev.is_finite() {
                        return Err("non-finite compact action value");
                    }
                    Some(ev)
                } else {
                    None
                };
            }
        }
        Ok(())
    }
}

#[test]
fn facing_a_check_raise_charges_the_prior_bet_and_removes_blockers() {
    let mut spot: crate::Spot = crate::from_json(crate::DEMO.as_bytes()).unwrap();
    spot.oop_range = "AsAd:0.6,3d3s:0.3".into();
    spot.ip_range = "AsAh:0.5,QhQs:0.25,As3d:0.1".into();
    spot.lines.clear();
    spot.river.bet = vec![50.];
    spot.river.raise = vec![50.];
    spot.raise_cap = 1;
    spot.max_iterations = 1;
    let cancel = AtomicBool::new(false);
    let reports = Trainer::new(spot, &cancel)
        .unwrap()
        .run_with_reports(super::Schedule::Stock, &cancel, |_| {})
        .unwrap();
    let decision = reports
        .outcome
        .layout
        .tree()
        .decision(&["check", "bet:5", "raise:15"])
        .unwrap();
    let node = &reports.nodes[decision.index];
    // Uniform first round. OOP checked then raised, IP only bet.
    assert_eq!(node.opponent_reach, 1. / 6.);
    for h in &node.combos {
        assert_eq!(h.reach, h.weight / 2.);
        assert_eq!(h.strategy, [0.5; 2]);
        match h.cards.as_str() {
            "AsAh" => {
                assert_eq!(h.ev[0], Some(-5.));
                assert!((h.ev[1].unwrap() - 25.).abs() < 1e-5);
            }
            "QsQh" => assert!((h.ev[1].unwrap() + 5. / 3.).abs() < 1e-5),
            "As3d" => assert_eq!(h.ev, [None; 2]),
            _ => panic!("unexpected hand {}", h.cards),
        }
    }
}
