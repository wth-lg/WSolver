use super::*;
use crate::desktop::paint::right;
use wsolver::{postflop::update::METHODS, table::turn::MethodScore};

pub(super) struct Panel {
    pub visible: bool,
    selected: usize,
    original: usize,
    copied: Option<usize>,
    allowance: Option<usize>,
    remaining: bool,
    scores: [Option<MethodScore>; METHODS.len()],
    active: Option<Trial>,
    error: Option<String>,
}
struct Trial {
    job: Job<Option<MethodScore>>,
    stop: Arc<AtomicBool>,
    count: Arc<AtomicU32>,
    method: usize,
}
impl Drop for Trial {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Panel {
    pub(super) fn new(score: MethodScore) -> Self {
        let mut scores = [None; METHODS.len()];
        scores[score.index] = Some(score);
        Self {
            visible: false,
            original: score.index,
            copied: None,
            allowance: None,
            remaining: false,
            selected: usize::from(score.index == 0),
            scores,
            active: None,
            error: None,
        }
    }
    fn start(&mut self, ui: &Ui, d: &FlopStudy, s: &Arc<Solution>, method: usize) {
        let (stop, count) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicU32::new(0)),
        );
        let (d, s, flag, step) = (d.clone(), s.clone(), stop.clone(), count.clone());
        let mut d = d;
        d.memory_mib = self.allowance.unwrap_or(d.memory_mib);
        let job = Job::start(ui.ctx(), move || {
            let mut opts = d.options(s.game().chips().pot)?;
            opts.method = METHODS[method].0;
            let pool = ThreadPoolBuilder::new()
                .num_threads(d.workers)
                .build()
                .map_err(|e| e.to_string())?;
            let start = Instant::now();
            let result = s.trial(opts, &pool, &flag, |p| {
                step.store(p.round, Ordering::Relaxed)
            })?;
            Ok(result.map(|fit| fit.method_score(start.elapsed())))
        });
        self.active = Some(Trial {
            job,
            stop,
            count,
            method,
        });
        self.error = None;
        ui.ctx().request_discard("Train another method");
    }
    fn poll(&mut self, ui: &Ui, d: &FlopStudy, s: &Arc<Solution>) {
        if let Some(t) = &self.active
            && let Some(result) = t.job.poll(ui.ctx())
        {
            let stopped = t.stop.load(Ordering::Relaxed);
            self.active = None;
            if !stopped {
                match result {
                    Ok(Some(v)) => {
                        self.scores[v.index] = Some(v);
                        if self.remaining
                            && let Some(m) = self.scores.iter().position(Option::is_none)
                        {
                            self.start(ui, d, s, m);
                            return;
                        }
                    }
                    Err(e) => self.error = Some(e),
                    Ok(None) => {}
                }
            }
            self.remaining = false;
        }
    }
    fn csv(&self, d: &FlopStudy, s: &Solution) -> String {
        use chop_solver::cards::card_name;
        use std::fmt::Write;
        let mut csv = String::from(
            "flop,turn_set,seats_dealt,pot_bb,workers,history,max_rounds,goal_pct,method,original,rounds,gap_pct,check_pct,training_ms\n",
        );
        let g = s.game();
        let chips = g.chips();
        let board = g.board().map(card_name).concat();
        let turns = if d.turns.is_empty() {
            "all".to_owned()
        } else {
            d.turns
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join("+")
        };
        let pot = f64::from(chips.pot) / f64::from(chips.blind);
        let goal = d
            .goal_bp
            .map_or(String::new(), |bp| format!("{:.2}", f64::from(bp) / 100.));
        for row in self.scores.iter().flatten() {
            writeln!(
                csv,
                "{board},{turns},{},{pot},{},{},{},{goal},{},{},{},{:.9},{:.8},{:.4}",
                d.source.preflop.game.stacks.len(),
                d.workers,
                resources::precision(d),
                d.rounds,
                METHODS[row.index].2,
                row.index == self.original,
                row.rounds,
                row.gap_pct,
                row.checks * 100.,
                row.elapsed.as_secs_f64() * 1000.
            )
            .unwrap();
        }
        csv
    }
    fn table(&mut self, ui: &Ui, r: Rect) {
        let at = |x, y| pos2(r.left() + r.width() * x, r.top() + y);
        let cols = [0.34, 0.58, 0.79, 0.99];
        label(ui, at(0.02, 13.), "Method", 14., MUTED);
        for (x, heading) in cols
            .into_iter()
            .zip(["Rounds", "Gap (% pot)", "Check", "Time"])
        {
            right(ui, at(x, 13.), heading, 14., MUTED);
        }
        let h = ((r.height() - 39.) / METHODS.len() as f32).min(65.);
        for (i, &(_, name, _)) in METHODS.iter().enumerate() {
            let y = 35. + h * i as f32;
            let cell = rect(r.left(), r.top() + y, r.width(), h - 5.);
            let selected = self.selected == i;
            if selected || i % 2 == 0 {
                ui.painter().rect_filled(
                    cell,
                    7,
                    if selected {
                        WELL
                    } else {
                        Color32::from_white_alpha(4)
                    },
                );
            }
            let button_area = cell.with_max_x(at(0.225, 0.).x);
            if button(ui, button_area, name, selected.then_some(MINT)) {
                self.selected = i;
                self.error = None;
                ui.ctx().request_discard("Inspect method");
            }
            let detail = if let Some(v) = self.scores[i] {
                let vals = [
                    v.rounds.to_string(),
                    format!("{:.5}%", v.gap_pct),
                    format!("{:.2}%", 100. * v.checks),
                    format!("{:.2} s", v.elapsed.as_secs_f64()),
                ];
                for (j, x) in cols.iter().enumerate() {
                    right(
                        ui,
                        pos2(at(*x, 0.).x, cell.center().y),
                        &vals[j],
                        15.,
                        if j == 1 { MINT } else { TEXT },
                    );
                }
                format!(
                    "{} rounds, gap {} of pot, checks {}, training time {}",
                    vals[0], vals[1], vals[2], vals[3]
                )
            } else {
                let msg = if self.active.as_ref().is_some_and(|t| t.method == i) {
                    "Solving…"
                } else {
                    "Not run"
                };
                label(
                    ui,
                    cell.left_center() + vec2(button_area.width() + 16., 0.),
                    msg,
                    14.,
                    MUTED,
                );
                msg.into()
            };
            readout(
                ui,
                cell.with_min_x(button_area.right() + 4.),
                ("method score", i),
                || format!("{name}. {detail}"),
            );
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        d: &FlopStudy,
        s: &Arc<Solution>,
    ) {
        self.poll(ui, d, s);
        heading(ui, head.left_center(), "Compare methods", 22., TEXT);
        let count = self.scores.iter().flatten().count();
        let original = METHODS[self.original].1;
        let summary = format!(
            "{count} of {} complete    ·    Your solution uses {original}",
            METHODS.len()
        );
        label(
            ui,
            head.left_center() + vec2(230., 0.),
            &summary,
            15.,
            MUTED,
        );
        let copy = if self.copied == Some(count) {
            format!("Copied {count} of {}", METHODS.len())
        } else {
            "Copy CSV".into()
        };
        if button(
            ui,
            rect(head.right() - 335., head.top(), 151., head.height()),
            &copy,
            None,
        ) {
            ui.ctx().copy_text(self.csv(d, s));
            self.copied = Some(count);
            ui.ctx().request_repaint();
        }
        if self.active.is_none()
            && (button(
                ui,
                head.with_min_x(head.right() - 173.),
                "Back to solution",
                None,
            ) || key(ui, Key::Escape))
        {
            self.visible = false;
            self.allowance = None;
            self.copied = None;
            ui.ctx().request_discard("Return to your solution");
            return;
        }
        let x = area.left() + area.width() * 0.62;
        let table = area.with_max_x(x - 6.);
        let side = area.with_min_x(x + 6.);
        panel(ui, table);
        panel(ui, side);
        self.table(ui, table.shrink(17.));
        let a = side.shrink(20.);
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let (_, name, k) = METHODS[self.selected];
        let what = method::description(k);
        heading(ui, row(0., 25.).left_center(), name, 21., TEXT);
        paragraph(ui, row(39., 80.), what, MUTED);
        let rule = d.goal_bp.map_or_else(
            || format!("{} rounds", d.rounds),
            |v| format!("{} rounds or {}", d.rounds, stop::display(v)),
        );
        let cost = s.comparison_bytes().div_ceil(1 << 20);
        let limit = self.allowance.unwrap_or(d.memory_mib);
        let fits = cost <= limit;
        let use_memory = if self.allowance.is_some() {
            format!("{cost} MiB    ·    Comparison only")
        } else {
            format!("{cost} of {limit} MiB with both strategies")
        };
        let detail = format!(
            "{}    ·    {}",
            resources::workers(d),
            resources::precision(d)
        );
        heading(ui, row(120., 24.).left_center(), &rule, 17., TEXT);
        label(ui, row(149., 21.).left_center(), &detail, 15., MUTED);
        label(
            ui,
            row(178., 21.).left_center(),
            &use_memory,
            15.,
            if fits { MINT } else { GOLD },
        );
        let note = "A smaller gap leaves less room to improve against the other player. Check is how often the first player checks across all hands. Time excludes shared setup.";
        paragraph(ui, row(219., 102.), note, TEXT);
        let action = a.with_min_y(a.bottom() - 41.);
        let trial = action.with_max_x(action.center().x - 4.);
        let batch = action.with_min_x(action.center().x + 4.);
        if self.active.is_none()
            && fits
            && let Some(m) = self.scores.iter().position(Option::is_none)
            && (button(ui, batch, "Run remaining", None) || key(ui, Key::R))
        {
            self.remaining = true;
            self.start(ui, d, s, m);
        }
        let status = if let Some(t) = &self.active {
            if t.stop.load(Ordering::Relaxed) {
                "Stopping safely…".into()
            } else {
                if button(ui, action, "Stop comparison", Some(GOLD)) || key(ui, Key::Escape) {
                    t.stop.store(true, Ordering::Relaxed);
                }
                format!(
                    "{}{}    ·    {} of {} rounds",
                    if self.remaining {
                        "All methods    ·    "
                    } else {
                        ""
                    },
                    METHODS[t.method].1,
                    t.count.load(Ordering::Relaxed),
                    d.rounds
                )
            }
        } else if !fits {
            if cost <= wsolver::MAX_SOLVE_MIB {
                if button(ui, action, &format!("Use {cost} MiB"), Some(GOLD)) {
                    self.allowance = Some(cost);
                    self.error = None;
                    ui.ctx().request_discard("Set the comparison limit");
                }
                format!(
                    "Allow more until you go back. Your study keeps its {} MiB limit. Leave room for the app.",
                    d.memory_mib
                )
            } else {
                "Both strategies exceed 8 GiB together. Try a smaller study or compact history."
                    .into()
            }
        } else if count == METHODS.len() {
            let best = self
                .scores
                .iter()
                .flatten()
                .min_by(|a, b| a.gap_pct.total_cmp(&b.gap_pct))
                .unwrap();
            format!(
                "Smallest measured gap here    ·    {} ({:.5}%). Check more rounds before choosing a default.",
                METHODS[best.index].1, best.gap_pct
            )
        } else if self.scores[self.selected].is_some() {
            "Select a method without a score to run it on the same hands and board.".into()
        } else {
            if button(ui, trial, &format!("Run {name}"), Some(MINT)) || key(ui, Key::Enter) {
                self.start(ui, d, s, self.selected);
            }
            "Run one method or all remaining methods, one at a time. Your strategy stays available."
                .into()
        };
        let line = self.error.as_ref().unwrap_or(&status);
        paragraph(
            ui,
            action.translate(vec2(0., -70.)).expand2(vec2(0., 8.)),
            line,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        readout(ui, a, "comparison details", || {
            format!("{summary}. {name}. {what} {rule}. {detail}. {use_memory}. {note} {line}")
        });
    }
}
