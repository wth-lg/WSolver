use super::*;
use std::sync::mpsc::{Receiver, channel};
use wsolver::table::turn::MethodScore;

struct Batch {
    rows: Receiver<MethodScore>,
    end: Job<bool>,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct Field {
    batch: Option<Batch>,
    rows: Vec<MethodScore>,
    error: Option<String>,
}

impl Drop for Batch {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Field {
    fn start(&mut self, ctx: &Context, t: Tuning, trial: Arc<Trial>) {
        let (tx, rows) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let end = Job::start(ctx, move || {
            let pool = ThreadPoolBuilder::new()
                .num_threads(t.workers)
                .build()
                .map_err(|e| e.to_string())?;
            let all = trial.compare_methods(t.rounds, t.bytes(), &pool, &stop, |r| {
                let _ = tx.send(r);
            })?;
            Ok(all)
        });
        self.rows.clear();
        self.error = None;
        self.batch = Some(Batch { rows, end, cancel });
        ctx.request_discard("Compare all learning methods");
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        t: Tuning,
        trial: &Arc<Trial>,
    ) -> bool {
        if let Some(b) = &self.batch {
            let end = b.end.poll(ui.ctx());
            self.rows.extend(b.rows.try_iter());
            if let Some(done) = end {
                self.batch = None;
                match done {
                    Ok(true) => self.rows.sort_by(|a, b| a.gap_pct.total_cmp(&b.gap_pct)),
                    Ok(false) => {
                        self.error = Some("Stopped. Only completed methods are shown.".into())
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        heading(ui, head.left_center(), "All learning methods", 20., TEXT);
        let back = head.with_min_x(head.right() - 165.);
        let running = self.batch.is_some();
        let done = self.rows.len() == METHODS.len();
        let fits = trial.bytes() <= t.bytes();
        if let Some(b) = &self.batch {
            if b.cancel.load(Ordering::Relaxed) {
                heading(ui, back.left_center(), "Stopping…", 16., GOLD);
            } else if button(ui, back, "Stop run", None) || key(ui, Key::Escape) {
                b.cancel.store(true, Ordering::Relaxed);
                ui.ctx().request_discard("Stop the method comparison");
            }
        } else {
            if button(ui, back, "Back to compare", None) || key(ui, Key::Escape) {
                return true;
            }
            if fits
                && !done
                && button(
                    ui,
                    rect(back.left() - 186., back.top(), 176., back.height()),
                    "Run all nine",
                    Some(MINT),
                )
            {
                self.start(ui.ctx(), t, Arc::clone(trial));
                return false;
            }
        }
        panel(ui, area);
        let b = area.shrink(23.);
        let at = |y: f32| b.left_top() + vec2(0., y);
        let status = if running {
            format!("{} of {} complete", self.rows.len(), METHODS.len())
        } else if done {
            "Ranked by local gap".to_string()
        } else {
            "Same turn and river bets".to_string()
        };
        heading(ui, at(10.), &status, 19., MINT);
        let note = format!(
            "{} rounds each    ·    {} workers    ·    {:.1} MiB needed",
            t.rounds,
            t.workers,
            trial.bytes() as f64 / 1048576.
        );
        right(ui, pos2(b.right(), at(10.).y), &note, 16., TEXT);
        let subtitle = if done {
            "A smaller gap means less room to improve against these strategies. Timing includes the final gap check."
        } else {
            "Each method starts fresh and uses every round. Early stopping is off. Your original solve stays open."
        };
        label(ui, at(42.), subtitle, 15., TEXT);
        let table = b.with_min_y(at(71.).y).with_max_y(b.bottom() - 47.);
        self.table(ui, table, t, done);
        let note2 = if let Some(ref e) = self.error {
            e.as_str()
        } else if !fits {
            "Increase the memory limit or simplify the betting options before running all methods."
        } else if done {
            "Check shows how often the first player checks across the entire range. These results apply only to this setup."
        } else {
            "Solves run one at a time. You can stop after any method and keep its results on this screen."
        };
        label(
            ui,
            pos2(b.left(), b.bottom() - 13.),
            note2,
            15.,
            if self.error.is_some() || !fits {
                GOLD
            } else {
                MUTED
            },
        );
        readout(ui, head, "all method status", || {
            format!("{status}. {note}. {subtitle} {note2}")
        });
        false
    }

    fn table(&self, ui: &Ui, b: Rect, t: Tuning, done: bool) {
        let x = |part: f32| b.left() + b.width() * part;
        let y = b.top() + 11.;
        let col = [x(0.02), x(0.28), x(0.62), x(0.81), x(0.98)];
        for (i, name) in ["Method", "Local gap   ·   % of pot", "", "Check", "Time"]
            .iter()
            .enumerate()
        {
            if i <= 1 {
                heading(ui, pos2(col[i], y), name, 14., MUTED)
            }
            if i >= 3 {
                right(ui, pos2(col[i], y), name, 14., MUTED)
            }
        }
        let max = self.rows.iter().map(|s| s.gap_pct).fold(1e-12f64, f64::max);
        let h = (b.height() - 30.) / METHODS.len() as f32;
        for j in 0..METHODS.len() {
            let row = self.rows.get(j);
            let i = row.map_or(j, |s| s.index);
            let title = METHODS[i].1;
            let name = if i == t.index {
                format!("{title}   ·   Yours")
            } else {
                title.to_owned()
            };
            let r = rect(b.left(), b.top() + 30. + h * j as f32, b.width(), h - 3.);
            let y = r.center().y;
            let best = done && row.is_some_and(|s| s.gap_pct == self.rows[0].gap_pct);
            let tint = if best {
                MINT
            } else if i == t.index {
                GOLD
            } else {
                TEXT
            };
            ui.painter()
                .rect_filled(r, 7, if best { rgb(16, 51, 52) } else { WELL });
            heading(ui, pos2(col[0], y), &name, 16., tint);
            let text = if let Some(s) = row {
                let gap = format!("{:.5}%", s.gap_pct);
                let check = format!("{:.2}%", 100. * s.checks);
                let elapsed = format!("{:.0} ms", s.elapsed.as_secs_f64() * 1000.);
                let w = col[2] - col[1] - 128.;
                ui.painter()
                    .rect_filled(rect(col[1], y - 4., w, 8.), 4, rgb(44, 61, 78));
                if s.gap_pct > 0. {
                    ui.painter().rect_filled(
                        rect(col[1], y - 4., (w * (s.gap_pct / max) as f32).max(2.), 8.),
                        4,
                        tint,
                    );
                }
                for (k, v) in [(2, &gap), (3, &check), (4, &elapsed)] {
                    right(
                        ui,
                        pos2(col[k], y),
                        v,
                        16.,
                        if k == 2 { tint } else { TEXT },
                    );
                }
                format!("Gap {gap} of pot. Checks {check}. Time {elapsed}.")
            } else {
                let state = if self.batch.is_some() && j == self.rows.len() {
                    "Solving…"
                } else {
                    "—"
                };
                label(ui, pos2(col[1], y), state, 15., MUTED);
                state.to_string()
            };
            readout(ui, r, ("turn method row", j), || format!("{name}. {text}"));
        }
    }
}
