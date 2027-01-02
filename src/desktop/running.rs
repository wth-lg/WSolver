use super::{
    model::{Compact, Failure, Setup, Study, schedule_name},
    paint::*,
};
use eframe::egui::*;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::Instant,
};

#[derive(Clone, Copy)]
enum Stage {
    Waiting,
    Preparing,
    Measured { round: u32, seconds: f64, gap: f64 },
}

pub(super) enum Run {
    Regular,
    Guarded,
    #[cfg(target_os = "macos")]
    Wide(super::wide::Approved),
}

pub(super) struct Job {
    pub started: Instant,
    pub rx: Receiver<Result<Study, Failure>>,
    guarded: bool,
    pub(super) wide_mib: Option<usize>,
    cancel: Arc<AtomicBool>,
    latest: Arc<Mutex<Stage>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl Job {
    pub fn start(
        ctx: Context,
        input: Setup,
        run: Run,
        drain: impl FnOnce() + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let latest = Arc::new(Mutex::new(Stage::Waiting));
        let guarded = !matches!(run, Run::Regular);
        let wide_mib = match &run {
            #[cfg(target_os = "macos")]
            Run::Wide(approved) => Some(approved.mib()),
            _ => None,
        };
        let job = Self {
            started: Instant::now(),
            rx,
            guarded,
            wide_mib,
            cancel: cancel.clone(),
            latest: latest.clone(),
        };
        thread::spawn(move || {
            drain();
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let result = if guarded || input.limits.compact.is_some() {
                *latest.lock().unwrap() = Stage::Preparing;
                let notify = |p: wsolver::postflop::Progress| {
                    *latest.lock().unwrap() = Stage::Measured {
                        round: p.iterations,
                        seconds: p.seconds,
                        gap: p.exploitability_pct,
                    };
                };
                match run {
                    #[cfg(target_os = "macos")]
                    Run::Wide(approved) => approved
                        .solve(&input.line, &cancel, notify)
                        .map_err(Failure::from),
                    _ => input.run_compact(guarded, &cancel, notify),
                }
            } else {
                input.solve().map_err(Failure::from)
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        job
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn show(&self, ui: &Ui, area: Rect, input: &Setup, method: Compact) {
        panel(ui, area);
        let limits = input.limits;
        let mode = if self.guarded { "Guarded" } else { "Regular" };
        let schedule = schedule_name(method.schedule());
        let threads = match input.threads.trim().parse::<usize>() {
            Ok(1) => " · 1 thread requested".into(),
            Ok(n) => format!(" · {n} threads requested"),
            Err(_) => String::new(),
        };
        let title = format!("Compact · {mode} checks · {schedule}{threads}");
        let (status, detail) = if self.cancelled() {
            (
                "Cancelling…".into(),
                "Waiting for the worker to finish. This result will be discarded.".into(),
            )
        } else {
            match *self.latest.lock().unwrap() {
                Stage::Waiting => (
                    "Waiting for previous work…".into(),
                    "The solve timer starts after the previous job finishes.".into(),
                ),
                Stage::Preparing => (
                    "Preparing Compact…".into(),
                    "Setting up the game and waiting for the first full check.".into(),
                ),
                Stage::Measured {
                    round,
                    seconds,
                    gap,
                } => {
                    let gap = if gap > 0. && gap < 0.0001 {
                        format!("{gap:.2e}")
                    } else {
                        format!("{gap:.6}")
                    };
                    (
                        format!("Last full check   ·   Round {round}"),
                        format!("Measured gap   {gap}% of pot    ·    {seconds:.2} s at check"),
                    )
                }
            }
        };
        let budget = if let Some(mib) = self.wide_mib {
            format!(
                "This run only   ·   Round limit {}   ·   240 s   ·   {mib} MiB",
                limits.max_iterations
            )
        } else {
            format!(
                "Limits   {} rounds   ·   {} s including setup   ·   {} MiB",
                limits.max_iterations, limits.max_seconds, limits.max_memory_mb
            )
        };
        let note = if self.guarded {
            "Both seats train every round. Some checks stop early when one seat already rules out the target. Only full checks appear here."
        } else {
            "Both seats train every round. The gap measures the whole strategy at the last full check."
        };
        let p = area.center() - vec2(225., 119.);
        heading(ui, p, &title, 16., MINT);
        heading(ui, p + vec2(0., 39.), &status, 25., TEXT);
        label(ui, p + vec2(0., 73.), &detail, 16., TEXT);
        label(ui, p + vec2(0., 103.), &budget, 14., MUTED);
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 123.), vec2(450., 64.)),
            note,
            MUTED,
        );
        readout(
            ui,
            Rect::from_min_size(p - vec2(0., 12.), vec2(450., 195.)),
            "compact progress",
            || format!("{title}. {status}. {detail}. {budget}. {note}"),
        );
        right(
            ui,
            p + vec2(450., 212.),
            format!(
                "{:.2} s since request",
                self.started.elapsed().as_secs_f32()
            ),
            14.,
            MUTED,
        );
        if self.cancelled() {
            return;
        }
        let cancel = keyed_button(
            ui,
            rect(p.x, p.y + 192., 134., 40.),
            "Cancel solve",
            None,
            ("cancel solve", self.started),
        );
        cancel.widget_info(|| WidgetInfo::labeled(Role::Button, cancel.enabled(), "Cancel solve"));
        label(ui, p + vec2(148., 212.), "Esc", 14., MUTED);
        if cancel.clicked()
            || (ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && !ui.ctx().text_edit_focused()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.cancel();
            ui.ctx().request_repaint();
        }
    }
}
