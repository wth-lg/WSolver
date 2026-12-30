use super::*;
use wsolver::{table::Action, three::physical::Reading};

pub(super) struct Report {
    pub solution: Arc<Solution>,
    first: Arc<Reading>,
    pub(super) study: Study,
}

impl Report {
    fn answer(&self, [a, b]: [Card; 2]) -> Option<([f64; 2], [f64; 2])> {
        let Reading::Act(first) = self.first.as_ref() else {
            return None;
        };
        let (i, hand) = first
            .decision
            .hands
            .iter()
            .enumerate()
            .find(|(_, h)| h.cards == [a, b] || h.cards == [b, a])?;
        let price = first.prices[i].as_ref()?;
        Some((
            [hand.policy[0], hand.policy[1]],
            [price.after[0] / 100., price.after[1] / 100.],
        ))
    }

    pub(super) fn rows(&self, ui: &Ui, r: Rect, hero: [Card; 2], side: usize) {
        let Some((p, ev)) = self.answer(hero) else {
            return;
        };
        for (i, (name, tone)) in [("Check", MINT), ("Shove", GOLD)].into_iter().enumerate() {
            let y = r.bottom() - 103. + 32. * i as f32;
            let bar = rect(r.left() + 66., y - 4., r.width() - 265., 8.);
            ui.painter().rect_filled(bar, 4, WELL);
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * p[i] as f32),
                4,
                tone,
            );
            let rate = walk::frequency(p[i]);
            let net = format!("{:+.3} bb", ev[i]);
            heading(ui, pos2(r.left(), y), name, 16., tone);
            right(ui, pos2(r.right() - 110., y), &rate, 16., TEXT);
            right(ui, pos2(r.right(), y), &net, 16., TEXT);
            readout(
                ui,
                rect(r.left(), y - 14., r.width(), 28.),
                ("move", side, i),
                || format!("{name}. {rate}. Average net {net}."),
            );
        }
    }
}

#[derive(Default)]
pub(in super::super) struct Pair {
    pub(super) reports: [Option<Report>; 2],
    pub(super) changes: Option<changes::List>,
    pub(super) picker: Option<picker::Picker>,
    pub(super) chosen: Option<[Card; 2]>,
    viewing: usize,
    pub(super) calls: Option<(usize, walk::Calls)>,
    job: Option<Job<Report>>,
    error: Option<String>,
}

impl Pair {
    pub(in super::super) fn explore(
        &mut self,
        side: usize,
        [a, b]: [Card; 2],
    ) -> Option<walk::Walk> {
        let report = self.reports.get(side)?.as_ref()?;
        let Reading::Act(first) = report.first.as_ref() else {
            return None;
        };
        let index = first
            .decision
            .hands
            .iter()
            .position(|h| h.cards == [a, b] || h.cards == [b, a])?;
        self.viewing = side;
        Some(walk::Walk::preview(
            &report.solution,
            report.study.memory_mib,
            &report.first,
            index,
        ))
    }

    pub(in super::super) fn focus(&self) -> &'static str {
        if self.viewing == 0 {
            "Explore flop"
        } else {
            "Explore turn"
        }
    }

    pub(in super::super) fn selected(&self) -> Option<(&Study, &Solution)> {
        let r = self.reports[self.viewing].as_ref()?;
        Some((&r.study, &r.solution))
    }

    fn start(&mut self, ui: &Ui) {
        self.error = None;
        let next = if self.reports[1].is_some() {
            Exit::Flop
        } else {
            Exit::Turn
        };
        let study = next.load().unwrap();
        match Job::start(ui.ctx().clone(), move |stop, progress| {
            let p = study.prepare_auto(stop)?;
            let solution = p.layout.solve_auto(p.options, stop, progress)?;
            let game = solution.profile.game();
            if !game
                .tree()
                .root()
                .choices()
                .map(|(a, _)| a)
                .eq([Action::Check, Action::RaiseTo(1700)])
            {
                return Err("This study requires a check or a 17 bb shove.".into());
            }
            let first = solution.profile.analyze_with_workers(
                0,
                game.cards().start(),
                solution.workers,
                study.memory_mib,
                stop,
            )?;
            Ok(Report {
                solution: Arc::new(solution),
                first: Arc::new(Reading::Act(first)),
                study,
            })
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
    }

    pub(super) fn poll(&mut self, ui: &Ui) {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(report) if self.reports[1].is_none() => {
                    self.reports[1] = Some(report);
                    self.start(ui);
                }
                Ok(report) => {
                    self.reports[0] = Some(report);
                    if let [Some(f), Some(t)] = &self.reports
                        && let (Reading::Act(a), Reading::Act(b)) =
                            (f.first.as_ref(), t.first.as_ref())
                    {
                        self.changes =
                            Some(changes::List::new(&a.decision.hands, &b.decision.hands));
                    }
                }
                Err(e) => self.error = Some(e),
            }
        }
    }

    pub(super) fn running(&self) -> bool {
        self.job.is_some()
    }

    pub(super) fn status(&self, side: usize, count: &str) -> String {
        if let Some(report) = &self.reports[side] {
            let m = report.solution.kept;
            format!("Round {}   ·   Largest gain {:.3}%", m.round, m.worst_pct)
        } else if let Some(job) = &self.job {
            if side == 0 && self.reports[1].is_none() {
                "Up next".into()
            } else if let Some(m) = job.progress() {
                format!(
                    "Computing   ·   Round {}   ·   {:.3}%",
                    m.round, m.worst_pct
                )
            } else {
                "Preparing cards…".into()
            }
        } else {
            count.into()
        }
    }

    pub(super) fn controls(&mut self, ui: &Ui, r: Rect, hero: [Card; 2]) {
        let foot = r.with_max_x(r.right() - 195.);
        let b = r.with_min_x(r.right() - 180.).with_max_y(r.top() + 42.);
        let mut text = "These are two separate studies. All three seats start with every available hand. After this betting round, the remaining cards run out with no more bets.".to_owned();
        if let Some(j) = &self.job {
            text = "Solving the turn first, then the flop. Each board starts with all hands. The goal is a largest possible gain of 0.5% of the pot or less for any one player changing strategy.".into();
            if button(
                ui,
                b,
                if j.stopping() {
                    "Stopping…"
                } else {
                    "Stop comparison"
                },
                None,
            ) {
                j.stop();
                ui.ctx().request_discard("Stop comparison");
            }
        } else if let [Some(f), Some(t)] = &self.reports {
            if button(ui, b, "Change hand", Some(GOLD)) {
                self.picker = Some(Default::default());
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Keep current")));
                ui.ctx()
                    .request_discard("Pick any hand that fits both boards");
            }
            if let (Some((a, _)), Some((b, _))) = (f.answer(hero), t.answer(hero)) {
                let delta = (b[1] - a[1]) * 100.;
                let change = if delta.abs() <= 0.001 {
                    "The two shove rates are within 0.001 percentage points of each other.".into()
                } else {
                    let direction = if delta < 0. { "less" } else { "more" };
                    format!(
                        "This hand shoves {:.3} percentage points {direction} often on the turn.",
                        delta.abs()
                    )
                };
                text = format!(
                    "{change} Amounts show the average net result of each move. Each board starts with all hands and no later betting."
                );
            }
        } else {
            if let Some(e) = &self.error {
                text.clone_from(e);
            }
            let name = if self.reports[1].is_some() {
                "Retry flop"
            } else {
                "Solve both"
            };
            if button(ui, b, name, Some(GOLD)) {
                self.start(ui);
                ui.ctx().request_discard("Solve both boards");
            }
        }
        paragraph(ui, foot, &text, MUTED);
        readout(ui, foot, "fresh ranges", || text.clone());
    }
}
