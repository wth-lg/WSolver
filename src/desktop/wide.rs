//! A Mac allowance belongs to one quoted plan and expires when that run ends.
use super::model::Study;
use super::paint::*;
use eframe::egui::*;
use std::{
    ffi::CStr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};
use wsolver::navigation::Tree;
use wsolver::postflop::{Progress, WideStockPlan};

pub(super) struct Offer {
    plan: Option<Box<WideStockPlan>>,
    error: Option<String>,
    seconds: f64,
}

impl Offer {
    pub fn new(tree: Tree, bytes: usize, cancel: &AtomicBool) -> Result<Self, String> {
        let mut spot = tree.spot().clone();
        let seconds = spot.max_seconds.unwrap_or(60.);
        spot.max_seconds = Some(240.);
        let plan = Tree::new(spot)?.plan_wide_stock(cancel)?;
        if plan.estimate().with_reports_bytes != bytes {
            return Err("The report estimate changed. Estimate again.".into());
        }
        Ok(Self {
            plan: Some(Box::new(plan)),
            error: None,
            seconds,
        })
    }

    pub fn confirm(&mut self, ui: &Ui, r: Rect, confirming: &mut Option<u64>) -> Option<Approved> {
        let plan = self.plan.as_ref()?;
        let spot = plan.tree().spot();
        let board = spot.board.split_whitespace().collect::<Vec<_>>().join(" ");
        let at = |y| r.left_top() + vec2(0., y);
        let title = "Run this flop once?";
        heading(ui, at(18.), title, 24., TEXT);
        let game = format!(
            "{board}   ·   Pot {} bb   ·   {} bb behind",
            spot.pot, spot.stack
        );
        let settings = format!(
            "Physical Stock · f32   ·   Threads {}   ·   Iteration limit {}   ·   Target {}% of pot",
            spot.threads, spot.max_iterations, spot.target_exploitability
        );
        let scope = sizes(spot);
        heading(ui, at(72.), &game, 19., TEXT);
        label(ui, at(105.), &settings, 15., TEXT);
        label(ui, at(134.), &scope, 14., MUTED);
        readout(ui, r.with_max_y(at(150.).y), "wide game", || {
            format!("{title} {game}. {settings}. {scope}")
        });

        let card = rect(r.left(), at(164.).y, r.width(), 120.);
        ui.painter().rect_filled(card, 10, WELL);
        let limit = format!(
            "This run only   ·   {} MiB   ·   Up to {} seconds",
            plan.minimum_mib(),
            plan.deadline_seconds()
        );
        let estimate = format!(
            "Solver estimate with reports   ·   {} bytes",
            plan.estimate().with_reports_bytes
        );
        let extra = "The app can use more memory. High memory pressure stops the solve. Close apps or try fewer sizes.";
        heading(ui, at(193.) + vec2(18., 0.), &limit, 20., MINT);
        label(ui, at(226.) + vec2(18., 0.), &estimate, 15., TEXT);
        label(ui, at(256.) + vec2(18., 0.), extra, 14., MUTED);
        readout(ui, card, "wide allowance", || {
            format!("{limit}. {estimate}. {extra}")
        });

        let terms = format!(
            "Guarded checks can miss the target. Starting replaces the result and ends its drill, even if you cancel.\nYou can save the setup. Results stay in this session only. No live mode or saved progress.\nYour ordinary limits stay at {} MiB and {} s.",
            spot.max_memory_mb, self.seconds
        );
        let area = rect(r.left(), at(314.).y, r.width(), 95.);
        paragraph(ui, area, &terms, TEXT);
        readout(ui, area, "wide terms", || terms.clone());
        if let Some(error) = &self.error {
            let area = rect(r.left(), at(421.).y, r.width(), 76.);
            paragraph(ui, area, error, CORAL);
            readout(ui, area, "wide refusal", || error.clone());
        }
        if button(
            ui,
            rect(r.left(), r.bottom() - 42., 172., 42.),
            "Back to estimate",
            None,
        ) {
            *confirming = None;
            self.error = None;
            ui.ctx().request_discard("Back to estimate");
            return None;
        }
        let run = keyed_button(
            ui,
            rect(r.right() - 195., r.bottom() - 42., 195., 42.),
            "Run wide once",
            Some(MINT),
            ("run wide", *confirming),
        );
        run.widget_info(|| WidgetInfo::labeled(Role::Button, run.enabled(), "Run wide once"));
        if run.clicked() && !ui.input(|i| i.key_pressed(Key::Escape)) {
            match Approved::check(plan) {
                Ok(()) => return self.plan.take().map(Approved),
                Err(error) => {
                    self.error = Some(error);
                    ui.ctx().request_repaint();
                }
            }
        }
        None
    }
}

fn sizes(spot: &wsolver::Spot) -> String {
    let custom = "Uses both current ranges and all bet and raise sizes from Study.";
    let mut streets = Vec::new();
    for (name, oop, ip) in [
        ("Flop", spot.flop.as_ref(), spot.flop_ip.as_ref()),
        ("Turn", spot.turn.as_ref(), spot.turn_ip.as_ref()),
        ("River", Some(&spot.river), spot.river_ip.as_ref()),
    ] {
        let Some(menu) = oop else {
            return custom.into();
        };
        if spot.raise_cap > 0
            || ip.is_some_and(|other| other.bet != menu.bet)
            || [menu, ip.unwrap_or(menu)]
                .iter()
                .any(|s| s.allin || s.bet_geometric || !s.bet_chips.is_empty() || s.bet.is_empty())
        {
            return custom.into();
        }
        let bets = menu
            .bet
            .iter()
            .map(|v| format!("{v}%"))
            .collect::<Vec<_>>()
            .join(" / ");
        streets.push(format!("{name} {bets}"));
    }
    let text = format!("Both seats  ·  {}  ·  No raises", streets.join("  ·  "));
    if text.len() <= 90 {
        text
    } else {
        custom.into()
    }
}

pub(super) struct Approved(Box<WideStockPlan>);

impl Approved {
    fn check(plan: &WideStockPlan) -> Result<(), String> {
        normal_pressure()?;
        // These are advisory counters. Keep half of file-backed pages in reserve
        // and leave room beyond the logical quote for the app and other work.
        let pages = unsafe { libc::sysconf(libc::_SC_PHYS_PAGES) };
        let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
        if pages <= 0 || size <= 0 {
            return Err(UNKNOWN.into());
        }
        let free = counter(c"vm.page_free_count")?;
        let files = counter(c"vm.page_pageable_external_count")?;
        let needed = (plan.minimum_mib() + 2048) << 20;
        if (pages as usize).saturating_mul(size as usize) / 2 < needed {
            return Err("Too little installed memory for this solve. Try fewer sizes.".into());
        }
        if (free + files / 2).saturating_mul(size as usize) < needed {
            return Err(
                "Too little memory free or reclaimable. Close other apps or try fewer sizes."
                    .into(),
            );
        }
        Ok(())
    }

    pub fn mib(&self) -> usize {
        self.0.minimum_mib()
    }

    pub fn solve(
        self,
        line: &[String],
        cancel: &AtomicBool,
        notify: impl FnMut(Progress),
    ) -> Result<Study, String> {
        Self::check(&self.0)?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Solve cancelled.".into());
        }
        let mib = self.mib();
        // Keep pressure cancellation distinct from a user cancellation. The
        // former must surface as an error even when the UI is in the background.
        let stop = AtomicBool::new(false);
        let solved = thread::scope(|scope| {
            let (done, rx) = mpsc::channel::<()>();
            let stop = &stop;
            let monitor = thread::Builder::new()
                .spawn_scoped(scope, move || {
                    while let Err(RecvTimeoutError::Timeout) =
                        rx.recv_timeout(Duration::from_millis(100))
                    {
                        let health = normal_pressure();
                        if cancel.load(Ordering::Relaxed) || health.is_err() {
                            stop.store(true, Ordering::Relaxed);
                            return health;
                        }
                    }
                    Ok(())
                })
                .map_err(|_| UNKNOWN.to_string())?;
            let result = self.0.run(mib, stop, notify);
            drop(done);
            monitor.join().map_err(|_| UNKNOWN.to_string())??;
            result
        })?;
        let mut study = Study::from_live(solved, line)?;
        study.guarded = true;
        study.wide = true;
        Ok(study)
    }
}

const UNKNOWN: &str = "Could not check memory on this Mac. Try fewer sizes.";

fn normal_pressure() -> Result<(), String> {
    if counter(c"kern.memorystatus_vm_pressure_level")? != 1 {
        return Err("Memory pressure is high. Close other apps or try fewer sizes.".into());
    }
    Ok(())
}

fn counter(name: &CStr) -> Result<usize, String> {
    let mut value = 0u32;
    let mut len = size_of_val(&value);
    // Read only. The kernel receives the exact buffer length and a terminated name.
    let code = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut value).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if code != 0 || len != size_of_val(&value) {
        return Err(UNKNOWN.into());
    }
    Ok(value as usize)
}
