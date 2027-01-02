//! Manual estimates use the same bounded tree as Solve, without training.
mod compact;

use super::{
    fields,
    model::{Compact, Limits, Setup, Storage, schedule_name},
    paint::*,
    running::Run,
};
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};
use wsolver::Estimate;

pub(super) enum Report {
    Native(Estimate, Option<u32>),
    Compact(Box<compact::Quote>),
}

type EstimateResult = Result<Report, String>;

fn estimate(input: Setup, previous: Option<usize>, cancel: &AtomicBool) -> EstimateResult {
    let tree = input.study_tree()?;
    if let Some(method) = input.limits.compact {
        tree.decision(&input.line)
            .map_err(|_| super::model::LINE_UNAVAILABLE)?;
        let plan =
            wsolver::postflop::Preflight::new(tree.spot().clone(), input.limits.sharing(), cancel)?;
        let quote = compact::Quote::new(&plan, method, previous)?;
        drop(plan);
        #[cfg(target_os = "macos")]
        let quote = quote.with_wide(tree, method, cancel)?;
        Ok(Report::Compact(Box::new(quote)))
    } else {
        let (estimate, raise) = super::model::native_price(tree.spot().clone())?;
        Ok(Report::Native(estimate, raise))
    }
}

#[derive(Default)]
pub(super) struct Panel {
    draft: Option<Draft>,
    // Keep a cancelled job here until it finishes so repeated clicks cannot
    // start a pool per edit. Only the draft that requested it can be Waiting.
    job: Option<Receiver<EstimateResult>>,
}

enum Preview {
    Idle,
    Waiting(Arc<AtomicBool>),
    Done(EstimateResult),
}

// Closing the modal and replacing a draft both cancel pending Compact work.
// The panel keeps its receiver until the worker drains.
impl Drop for Preview {
    fn drop(&mut self) {
        if let Self::Waiting(cancel) = self {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

struct Draft {
    estimate_on_open: bool,
    iterations: String,
    seconds: String,
    memory: String,
    storage: Storage,
    compact: bool,
    schedule: Compact,
    share: bool,
    threads: Option<usize>,
    preview: Preview,
    source: Option<(Box<Setup>, u64)>,
    #[cfg(target_os = "macos")]
    confirming: Option<u64>,
}

impl From<Limits> for Draft {
    fn from(limits: Limits) -> Self {
        Self {
            estimate_on_open: false,
            iterations: limits.max_iterations.to_string(),
            seconds: limits.max_seconds.to_string(),
            memory: limits.max_memory_mb.to_string(),
            storage: limits.storage,
            compact: limits.compact.is_some(),
            schedule: limits.compact.unwrap_or(Compact::Stock),
            share: limits.isomorphism,
            threads: None,
            preview: Preview::Idle,
            source: None,
            #[cfg(target_os = "macos")]
            confirming: None,
        }
    }
}

pub(super) enum Change {
    None,
    Applied,
    #[cfg(target_os = "macos")]
    Saved,
    Live,
    Solve(Run),
}

enum Action {
    #[cfg(target_os = "macos")]
    Saved,
    Start(Limits, Change),
    Estimate(Limits),
    Apply(Limits),
    Cancel,
}

impl Panel {
    pub fn open(&mut self, limits: Limits) {
        self.draft = Some(limits.into());
    }

    pub fn check_memory(&mut self, limits: Limits) {
        self.draft = Some(Draft {
            estimate_on_open: true,
            ..limits.into()
        });
    }

    pub fn dismiss(&mut self) {
        self.draft = None;
    }

    pub fn take_job(&mut self) -> Option<Receiver<EstimateResult>> {
        self.dismiss();
        self.job.take()
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(rx) = &self.job else { return };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Err("The estimator stopped. Try a smaller tree.".into())
            }
        };
        self.job = None;
        if let Some(draft) = &mut self.draft
            && matches!(draft.preview, Preview::Waiting(_))
        {
            draft.preview = Preview::Done(result);
        }
    }

    pub fn show(&mut self, ctx: &Context, setup: &mut Setup, blocked: Option<&str>) -> Change {
        self.poll(ctx);
        let Some(draft) = &mut self.draft else {
            return Change::None;
        };
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some((source, last)) = &mut draft.source {
            let pass = ctx.cumulative_pass_nr();
            if **source != *setup || *last + 1 != pass || blocked.is_some() {
                self.dismiss();
                return Change::None;
            }
            *last = pass;
        }
        let modal = Modal::new(Id::unique("solve settings"))
            .frame(
                Frame::new()
                    .inner_margin(24)
                    .corner_radius(18)
                    .fill(PANEL)
                    .stroke(Stroke::new(1., LINE)),
            )
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ctx, |ui| {
                let (_, area) = ui.allocate_space(vec2(720., 568.));
                draft.draw(ui, area, blocked, self.job.is_some())
            });
        if escape || modal.should_close() {
            #[cfg(target_os = "macos")]
            if draft.confirming.take().is_some() {
                ctx.request_discard("Back to estimate");
                return Change::None;
            }
            self.dismiss();
            return Change::None;
        }
        // Use the same one-shot worker and guards as the Estimate button.
        let requested = std::mem::take(&mut draft.estimate_on_open);
        let action = modal.inner.or_else(|| {
            (requested && blocked.is_none() && self.job.is_none())
                .then(|| draft.limits().ok().map(Action::Estimate))
                .flatten()
        });
        match action {
            #[cfg(target_os = "macos")]
            Some(Action::Saved) => return Change::Saved,
            Some(Action::Apply(limits)) => {
                let changed = draft.apply(setup, limits);
                self.dismiss();
                return if changed {
                    Change::Applied
                } else {
                    Change::None
                };
            }
            Some(Action::Start(limits, run)) => {
                draft.apply(setup, limits);
                self.dismiss();
                return run;
            }
            Some(Action::Cancel) => self.dismiss(),
            Some(Action::Estimate(limits)) => {
                if let Err(message) = setup.check_size() {
                    draft.preview = Preview::Done(Err(message));
                    return Change::None;
                }
                let mut input = setup.clone();
                // Never launch from a quote if the underlying game changes.
                draft.source = Some((Box::new(setup.clone()), ctx.cumulative_pass_nr()));
                let previous = draft.threads;
                draft.apply(&mut input, limits);
                let cancel = Arc::new(AtomicBool::new(false));
                let pending = Preview::Waiting(cancel.clone());
                let ctx = ctx.clone();
                let (tx, rx) = mpsc::sync_channel(1);
                let worker = thread::Builder::new().spawn(move || {
                    let result = estimate(input, previous, &cancel);
                    let _ = tx.send(result);
                    ctx.request_repaint();
                });
                if let Err(e) = worker {
                    draft.preview = Preview::Done(Err(format!("Could not start estimate. {e}")));
                } else {
                    self.job = Some(rx);
                    draft.preview = pending;
                }
            }
            None => {}
        }
        Change::None
    }
}

fn choices<T: Copy + Eq>(ui: &Ui, row: Rect, current: &mut T, options: &[(T, &str)]) -> bool {
    let step = (row.width() + 8.) / options.len() as f32;
    let before = *current;
    for (i, &(option, title)) in options.iter().enumerate() {
        let area = rect(
            row.left() + i as f32 * step,
            row.top(),
            step - 8.,
            row.height(),
        );
        if button(ui, area, title, (option == before).then_some(MINT)) {
            *current = option;
        }
    }
    before != *current
}

impl Draft {
    fn apply(&self, setup: &mut Setup, limits: Limits) -> bool {
        let changed = setup.limits != limits || self.threads.is_some();
        setup.limits = limits;
        if let Some(threads) = self.threads {
            setup.threads = threads.to_string();
        }
        changed
    }

    fn limits(&self) -> Result<Limits, String> {
        let whole = |s: &str, name: &str| {
            if s.len() > fields::INLINE_BYTES {
                return Err(format!(
                    "Clear the long {name} entry and enter a whole number."
                ));
            }
            s.trim()
                .parse()
                .map_err(|_| format!("Enter the {name} limit as a whole number without commas."))
        };
        let limits = Limits {
            max_iterations: whole(&self.iterations, "iteration")?,
            max_seconds: whole(&self.seconds, "time")?,
            max_memory_mb: whole(&self.memory, "memory")?,
            storage: if self.compact {
                Storage::F32
            } else {
                self.storage
            },
            compact: self.compact.then_some(self.schedule),
            isomorphism: self.share,
        };
        limits.validate()?;
        Ok(limits)
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        blocked: Option<&str>,
        pending: bool,
    ) -> Option<Action> {
        #[cfg(target_os = "macos")]
        if let Preview::Done(Ok(Report::Compact(quote))) = &mut self.preview {
            if blocked.is_some() || pending || quote.changed_threads(self.threads) {
                quote.wide = None;
                self.confirming = None;
            }
            if let Some(offer) = &mut quote.wide {
                if self.confirming.is_some() {
                    let approved = offer.confirm(ui, r, &mut self.confirming)?;
                    return Some(Action::Start(
                        self.limits().ok()?,
                        Change::Solve(Run::Wide(approved)),
                    ));
                }
                if button(
                    ui,
                    rect(r.right() - 363., r.top(), 185., 34.),
                    "Review wide solve",
                    Some(MINT),
                ) {
                    self.confirming = Some(ui.ctx().cumulative_pass_nr());
                    ui.ctx().request_discard("Review wide solve");
                    return None;
                }
            }
        }
        if self.compact
            && blocked.is_none()
            && !pending
            && let Preview::Done(Ok(Report::Compact(q))) = &self.preview
        {
            let needed = q.increase(self.threads);
            let cell = rect(r.right() - 508., r.top(), 134., 34.);
            if let Some(mib) = needed
                && button(ui, cell, &format!("Use {mib} MiB"), Some(GOLD))
            {
                self.memory = mib.to_string();
                ui.ctx().request_discard("Recheck the memory limit");
                return Some(Action::Estimate(self.limits().ok()?));
            }
        }
        if self.compact
            && let Preview::Done(result) = &self.preview
        {
            if compact::show(ui, r, result, &mut self.threads) {
                self.preview = Preview::Idle;
                ui.ctx().request_discard("Back to solve settings");
                return None;
            }
            let live = blocked.is_none();
            #[cfg(target_os = "macos")]
            let live = live && !matches!(result, Ok(Report::Compact(q)) if q.wide.is_some());
            return self.footer(ui, r, self.limits(), live, false);
        }
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 15.), "Solve settings", 24., TEXT);
        if button(
            ui,
            rect(r.right() - 148., y, 148., 32.),
            "Restore defaults",
            None,
        ) {
            *self = Limits::default().into();
        }
        #[cfg(target_os = "macos")]
        if button(
            ui,
            rect(r.right() - 298., y, 139., 32.),
            "Saved progress",
            None,
        ) {
            return Some(Action::Saved);
        }
        let solver = if cfg!(target_os = "macos") {
            rect(x + 178., y, 232., 32.)
        } else {
            rect(x + 205., y, 296., 32.)
        };
        let mut changed = choices(
            ui,
            solver,
            &mut self.compact,
            &[(false, "Native"), (true, "Compact solver")],
        );
        let compact = self.compact;
        if let Some(threads) = self.threads {
            heading(
                ui,
                pos2(x, y + 54.),
                format!("{} selected for this draft", compact::thread_count(threads)),
                15.,
                MINT,
            );
            if button(
                ui,
                rect(r.right() - 148., y + 40., 148., 30.),
                "Undo threads",
                None,
            ) {
                self.threads = None;
                changed = true;
                ui.ctx().request_discard("Restored original threads");
            }
        } else {
            label(
                ui,
                pos2(x, y + 49.),
                if compact {
                    "Compact uses f32. A suit-specific rule can reduce sharing and use more memory."
                } else {
                    "Both solvers support What if? locks. Only the original result can be saved."
                },
                14.,
                MUTED,
            );
        }
        let ceiling = Limits::LOCAL_MIB;
        let memory = format!("Memory  ·  1–{ceiling} MiB");
        for (i, (title, value)) in [
            ("Iterations  ·  1–100,000", &mut self.iterations),
            ("Time  ·  1–60 seconds", &mut self.seconds),
            (memory.as_str(), &mut self.memory),
        ]
        .into_iter()
        .enumerate()
        {
            changed |= super::field(
                ui,
                rect(
                    x + i as f32 * 246.,
                    y + 96.,
                    if i == 2 { 116. } else { 228. },
                    37.,
                ),
                title,
                value,
                false,
            );
            if value.len() <= fields::INLINE_BYTES {
                ui.ctx()
                    .accesskit_node_builder(ui.make_persistent_id(title), |node| {
                        node.set_label(title);
                    });
            }
        }
        let local = ceiling.to_string();
        let selected = self.memory == local;
        if button(
            ui,
            rect(x + 616., y + 96., 104., 37.),
            &format!("Use {} GiB", ceiling / 1024),
            selected.then_some(MINT),
        ) && !selected
        {
            self.memory = local;
            changed = true;
            ui.ctx().request_discard("Set the local memory allowance");
            if matches!(&self.preview, Preview::Done(_)) && blocked.is_none() && !pending {
                self.preview = Preview::Idle;
                return self.limits().ok().map(Action::Estimate);
            }
        }
        let expanded = self.memory.len() <= fields::INLINE_BYTES
            && self
                .memory
                .trim()
                .parse::<u32>()
                .is_ok_and(|m| m > Limits::STANDARD_MIB);
        let note = if expanded {
            "Large budgets are for local solves. Allow extra memory for the app. Sharing and saved progress have separate limits."
        } else if compact {
            "Time includes setup. The gap measures the average strategy at the last completed check."
        } else {
            "Time is checked after each iteration. Estimates, setup and reporting can add time."
        };
        label(ui, pos2(x, y + 152.), note, 14., MUTED);
        readout(ui, rect(x, y + 140., r.width(), 24.), "budget note", || {
            note.into()
        });

        let col = x + 370.;
        heading(
            ui,
            pos2(col, y + 185.),
            if compact {
                "Runout suit symmetry"
            } else {
                "River suit symmetry"
            },
            16.,
            TEXT,
        );
        let row = rect(x, y + 203., 348., 33.);
        if compact {
            heading(ui, pos2(x, y + 185.), "Training schedule", 16., TEXT);
            heading(ui, pos2(x, y + 297.), "Local predictors", 16., TEXT);
            for (offset, methods) in [
                (0., [Compact::Stock, Compact::Hs15, Compact::Hs30]),
                (41., [Compact::CfrPlus, Compact::DcfrPlus, Compact::Dcfr]),
                (112., [Compact::PcfrPlus, Compact::PdcfrPlus, Compact::Half]),
            ] {
                let buttons = methods.map(|s| (s, schedule_name(s.schedule())));
                let area = row.translate(vec2(0., offset));
                if choices(ui, area, &mut self.schedule, &buttons) {
                    changed = true;
                    ui.ctx()
                        .request_discard("Update selected training schedule");
                }
            }
        } else {
            heading(ui, pos2(x, y + 185.), "Training tables", 16., TEXT);
            changed |= choices(
                ui,
                row,
                &mut self.storage,
                &[
                    (Storage::F32, "Standard · f32"),
                    (Storage::I16, "Reduced · i16"),
                ],
            );
            paragraph(
                ui,
                rect(x, y + 246., 340., 48.),
                "Reduced tables use less memory but lose precision and can take longer to train.",
                MUTED,
            );
        }
        changed |= choices(
            ui,
            row.translate(vec2(col - x, 0.)),
            &mut self.share,
            &[(true, "Share equivalent"), (false, "Keep separate")],
        );
        paragraph(
            ui,
            rect(col, y + 246., 350., 48.),
            if compact {
                "Turns and rivers can share work if a suit swap preserves the board and both weighted ranges."
            } else {
                "Future rivers can share work when swapping suits preserves the board and both weighted ranges."
            },
            MUTED,
        );
        if compact {
            heading(ui, pos2(col, y + 297.), "Prediction cost", 16., TEXT);
            paragraph(
                ui,
                rect(col, y + 314., 350., 40.),
                "A third table raises memory for learned data by 50%. Speed depends on the spot.",
                MUTED,
            );
        }
        if changed {
            self.preview = Preview::Idle;
        }
        let limits = self.limits();
        let area = r
            .with_min_y(y + if compact { 362. } else { 316. })
            .with_max_y(r.bottom() - 52.);
        let estimate = self.estimate_card(ui, area, &limits, blocked, pending);
        if blocked.is_none()
            && !pending
            && let Preview::Done(Ok(Report::Native(_, Some(mib)))) = &self.preview
            && button(
                ui,
                rect(area.right() - 283., area.top() + 16., 136., 34.),
                &format!("Use {mib} MiB"),
                Some(GOLD),
            )
        {
            self.memory = mib.to_string();
            ui.ctx().request_discard("Recheck the memory limit");
            return Some(Action::Estimate(self.limits().ok()?));
        }
        if compact
            && blocked.is_none()
            && let Ok(settings) = limits
            && button(
                ui,
                rect(area.right() - 136., area.bottom() - 54., 120., 38.),
                "Run guarded",
                None,
            )
        {
            return Some(Action::Start(settings, Change::Solve(Run::Guarded)));
        }
        self.footer(ui, r, limits, blocked.is_none(), estimate)
    }

    fn footer(
        &self,
        ui: &Ui,
        r: Rect,
        limits: Result<Limits, String>,
        live: bool,
        estimate: bool,
    ) -> Option<Action> {
        let x = r.left();
        let compact = self.compact;
        let bottom = r.bottom() - 38.;
        let (solve, live) = match &self.preview {
            Preview::Done(Ok(Report::Native(e, _))) => (live && e.fits, false),
            Preview::Done(Ok(Report::Compact(q))) => {
                let (ordinary, extra) = q.fits(self.threads);
                (live && ordinary, live && extra)
            }
            _ => (false, live),
        };
        label(
            ui,
            pos2(x, bottom + 19.),
            if solve {
                "Replaces result and drill."
            } else if compact && live {
                "Either run replaces the result and ends its drill."
            } else {
                "Applying changes clears the answer and keeps your line."
            },
            14.,
            MUTED,
        );
        if button(
            ui,
            rect(r.right() - 226., bottom, 103., 38.),
            "Cancel",
            None,
        ) {
            return Some(Action::Cancel);
        }
        let apply = rect(r.right() - 112., bottom, 112., 38.);
        if let Ok(settings) = limits {
            if compact
                && live
                && button(
                    ui,
                    rect(r.right() - 350., bottom, 112., 38.),
                    "Start live",
                    None,
                )
            {
                return Some(Action::Start(settings, Change::Live));
            }
            let offset = if compact && live { 488. } else { 364. };
            if solve
                && button(
                    ui,
                    rect(r.right() - offset, bottom, 126., 38.),
                    "Apply & solve",
                    Some(MINT),
                )
                && !ui.input(|i| {
                    i.events.iter().any(|event| {
                        matches!(
                            event,
                            Event::Key {
                                key: Key::Enter | Key::Space,
                                repeat: true,
                                ..
                            }
                        )
                    })
                })
            {
                return Some(Action::Start(settings, Change::Solve(Run::Regular)));
            }
            if button(ui, apply, "Apply", (!solve).then_some(MINT)) {
                return Some(Action::Apply(settings));
            }
            if estimate {
                return Some(Action::Estimate(settings));
            }
        } else {
            ui.painter().text(
                apply.center(),
                Align2::CENTER_CENTER,
                "Apply",
                bold(14.),
                MUTED,
            );
        }
        None
    }

    fn estimate_card(
        &self,
        ui: &Ui,
        area: Rect,
        limits: &Result<Limits, String>,
        blocked: Option<&str>,
        pending: bool,
    ) -> bool {
        ui.painter().rect_filled(area, 12, WELL);
        let inner = area.shrink(16.);
        let calculate = rect(inner.right() - 120., inner.top(), 120., 34.);
        let can_run = limits.is_ok() && !pending && blocked.is_none();
        let requested = can_run && button(ui, calculate, "Estimate", None);
        if !can_run {
            ui.painter().text(
                calculate.center(),
                Align2::CENTER_CENTER,
                if matches!(self.preview, Preview::Waiting(_)) {
                    "Estimating…"
                } else if pending {
                    "Finishing…"
                } else {
                    "Estimate"
                },
                bold(14.),
                MUTED,
            );
        }
        if let Err(error) = limits {
            readout(
                ui,
                inner.with_max_x(calculate.left() - 12.),
                "limit error",
                || error.clone(),
            );
        }
        if self.compact {
            if let Err(error) = limits {
                paragraph(ui, inner.with_max_x(calculate.left() - 12.), error, CORAL);
            } else {
                let (title, detail) = guide(self.schedule);
                let name = schedule_name(self.schedule.schedule());
                let left = inner.with_max_x(inner.center().x - 12.);
                let right = inner.with_min_x(inner.center().x + 10.);
                heading(
                    ui,
                    left.left_top() + vec2(0., 8.),
                    format!("{name}  ·  {title}"),
                    17.,
                    MINT,
                );
                paragraph(ui, left.with_min_y(left.top() + 27.), detail, TEXT);
                heading(
                    ui,
                    right.left_top() + vec2(0., 12.),
                    "Live analysis",
                    17.,
                    TEXT,
                );
                paragraph(
                    ui,
                    right.with_min_y(right.top() + 39.),
                    blocked.unwrap_or("Pause and refine in memory. For regular checks, choose Apply then Solve spot."),
                    MUTED,
                );
                let (first, second) = if blocked.is_none() {
                    (
                        "Both seats train every round. A check can end early if one rules out the target.",
                        "For this run, fewer updates may mean an older full report at the time limit.",
                    )
                } else {
                    (
                        "Regret compares a move’s expected payoff with the strategy’s expected payoff that round.",
                        "Dealing a card keeps this solver. Strategy reports in Explore cards use Native.",
                    )
                };
                let p = inner.left_bottom() - vec2(0., 28.);
                label(ui, p, first, 14., TEXT);
                label(ui, p + vec2(0., 23.), second, 14., MUTED);
                readout(
                    ui,
                    inner.with_min_y(p.y - 9.).with_max_x(inner.right() - 130.),
                    "Compact checks",
                    || format!("{first} {second}"),
                );
            }
            return requested;
        }
        let info = inner
            .with_max_x(calculate.left() - 12.)
            .with_max_y(inner.bottom() - 28.);
        match (limits, &self.preview) {
            (Err(e), _) | (_, Preview::Done(Err(e))) => paragraph(ui, info, e, CORAL),
            (Ok(settings), Preview::Done(Ok(Report::Native(estimate, _)))) => {
                results(ui, inner, estimate, settings.max_memory_mb)
            }
            (_, _) => {
                heading(
                    ui,
                    info.left_top() + vec2(0., 16.),
                    "Tree estimate",
                    17.,
                    TEXT,
                );
                let message = if let Some(reason) = blocked {
                    reason
                } else if matches!(self.preview, Preview::Waiting(_)) {
                    "Counting nodes and sizing the tables on this Mac…"
                } else if pending {
                    "Finishing the previous estimate. Estimate again for the new settings."
                } else {
                    "Check the current board, ranges and bet sizes across all remaining streets before training."
                };
                paragraph(ui, info.with_min_y(info.top() + 43.), message, MUTED);
            }
        }
        label(
            ui,
            inner.left_bottom() - vec2(0., 7.),
            "Total includes the tree, training tables and showdown tables. The app can use more memory.",
            13.,
            MUTED,
        );

        requested
    }
}

fn guide(schedule: Compact) -> (&'static str, &'static str) {
    match schedule {
        Compact::Stock => (
            "Default DCFR",
            "Discounts positive and negative regrets using the current round. Recent play gets extra weight, based on (round + 1)³.",
        ),
        Compact::Hs15 => (
            "Adaptive discount",
            "Changes how fast regrets fade over the planned rounds. Recent play counts more than with Stock.",
        ),
        Compact::Hs30 => (
            "More weight on recent play",
            "Uses the same regret rule as HS-15. Weights recent play more heavily, so early rounds have less influence.",
        ),
        Compact::CfrPlus => (
            "Linear average",
            "Keeps positive regrets at full weight and resets negative ones to zero. Round weights rise in equal steps from the start.",
        ),
        Compact::DcfrPlus => (
            "Fourth-power average",
            "Discounts past regrets and resets negative ones to zero. Doubling the round number gives it 16 times the weight.",
        ),
        Compact::Dcfr => (
            "Reference rule",
            "Discounts positive and negative regrets using completed rounds. Doubling the round number gives it four times the weight.",
        ),
        Compact::PcfrPlus => (
            "Quadratic average",
            "Keeps positive regrets. Predicts the latest regret here will repeat. Round 2 counts four times as much as round 1.",
        ),
        Compact::PdcfrPlus => (
            "Fifth-power average",
            "Discounts past positive regrets. Predicts the latest regret here will repeat. Round 2 counts 32 times as much as round 1.",
        ),
        Compact::Half => (
            "Quadratic average",
            "Uses half the latest regret here as a forecast. Like PCFR+, keeps positive regrets and weights rounds by their square.",
        ),
    }
}

pub(super) fn memory(mib: f64) -> String {
    if mib < 1. / 1024. {
        format!("{:.0} B", mib * 1048576.)
    } else if mib < 0.01 {
        format!("{:.2} KiB", mib * 1024.)
    } else {
        format!("{mib:.3} MiB")
    }
}

fn results(ui: &Ui, r: Rect, estimate: &Estimate, budget: u32) {
    let (status, color) = if estimate.fits {
        ("Fits memory and node limits", MINT)
    } else if estimate.total_mb > f64::from(budget) {
        ("Over memory budget · Training blocked", CORAL)
    } else {
        ("Tree too large · Use fewer sizes or raises", CORAL)
    };
    heading(ui, r.left_top() + vec2(0., 16.), status, 17., color);
    for (i, (title, value)) in [
        ("Tree nodes", estimate.tree_nodes.to_string()),
        ("Training tables", memory(estimate.cells_mb)),
        ("Total memory", memory(estimate.total_mb)),
    ]
    .into_iter()
    .enumerate()
    {
        let p = r.left_top() + vec2(i as f32 * 232., 51.);
        label(ui, p, title, 13., MUTED);
        heading(ui, p + vec2(0., 26.), value, 20., TEXT);
    }
}
