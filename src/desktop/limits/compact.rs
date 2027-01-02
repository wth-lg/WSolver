//! Quote ordinary Study routes and retain an eligible one-shot plan on Mac.
use super::{Compact, EstimateResult, Limits, Report, memory, schedule_name};
use crate::desktop::paint::*;
use eframe::egui::*;
#[cfg(target_os = "macos")]
use wsolver::postflop::WideStockPlan;
use wsolver::postflop::{ChanceWork, CompactEstimate, Preflight, sharing::Mode};

pub struct Quote {
    current: CompactEstimate,
    alternative: Option<CompactEstimate>,
    turn_trial: bool,
    // Restore returns to the draft being quoted. Undo returns to Spot setup.
    previous: Option<usize>,
    #[cfg(target_os = "macos")]
    pub(super) wide: Option<crate::desktop::wide::Offer>,
}

pub(super) fn thread_count(n: usize) -> String {
    if n == 1 {
        "1 thread".into()
    } else {
        format!("{n} threads")
    }
}

// Local M3 Max experiment on 24 Stock turns with suit sharing requested.
// The trainer kept physical storage where the board or ranges required it.
fn turn_trial(plan: &Preflight, q: &CompactEstimate, method: Compact) -> Option<usize> {
    if method != Compact::Stock || q.requested != Mode::Suits || !matches!(q.threads, 8 | 16) {
        return None;
    }
    let n = match plan.turn_peak_work()? {
        0..3000 => 1,
        3000..6000 => 2,
        6000..44000 => 4,
        44000..90000 => 6,
        90000..150000 => 8,
        _ => return None,
    };
    (n < q.threads).then_some(n)
}

// The M3 Max trial covered a large physical Stock flop with later betting.
// Quote the larger pool on the same layout, without raising the draft budget.
fn flop_trial(q: &CompactEstimate, method: Compact) -> bool {
    cfg!(target_os = "macos")
        && method == Compact::Stock
        && q.threads == 8
        && q.requested == Mode::Physical
        && q.storage == Mode::Physical
        && q.payload_bytes >= 512 << 20
        && q.fits_with_reports()
        && q.fits_live()
        && matches!(
            q.chance,
            ChanceWork::Runouts {
                cards_per_branch: 49,
                betting: 1..,
                parallel: 1..,
                ..
            }
        )
        && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 16)
}

impl Quote {
    pub(super) fn new(
        plan: &Preflight,
        method: Compact,
        previous: Option<usize>,
    ) -> Result<Self, String> {
        let current = plan.estimate(method.schedule())?;
        let trial_threads = turn_trial(plan, &current, method);
        let mut trial_quote = None;
        let mut alternative = None;
        if let ChanceWork::Runouts {
            branches,
            parallel,
            max_split_threads: Some(max),
            ..
        } = current.chance
            && parallel < branches
        {
            // Try common pool sizes, preferring the largest that achieves the most splits.
            let mut best = parallel;
            for n in [32, 16, 8, 4, 2] {
                if n < current.threads && n <= max {
                    let candidate = plan.estimate_for(current.method, n)?;
                    if trial_threads == Some(n) {
                        trial_quote = Some(candidate);
                    }
                    if let ChanceWork::Runouts { parallel, .. } = candidate.chance
                        && parallel > best
                    {
                        best = parallel;
                        alternative = Some(candidate);
                    }
                }
            }
        }
        // Prefer a better split over either machine-specific trial.
        let turn_trial = alternative.is_none() && trial_threads.is_some();
        if alternative.is_none()
            && let Some(n) = trial_threads
        {
            alternative = Some(match trial_quote {
                Some(quote) => quote,
                None => plan.estimate_for(current.method, n)?,
            });
        } else if alternative.is_none() && flop_trial(&current, method) {
            let larger = plan.estimate_for(current.method, 16)?;
            if larger.fits_with_reports() && larger.fits_live() {
                alternative = Some(larger);
            }
        }
        Ok(Self {
            current,
            alternative,
            turn_trial,
            previous,
            #[cfg(target_os = "macos")]
            wide: None,
        })
    }

    pub(super) fn fits(&self, threads: Option<usize>) -> (bool, bool) {
        let selected = if self.changed_threads(threads) {
            let Some(other) = self
                .alternative
                .as_ref()
                .filter(|q| Some(q.threads) == threads)
            else {
                return (false, false);
            };
            other
        } else {
            &self.current
        };
        (selected.fits_with_reports(), selected.fits_live())
    }

    pub(super) fn increase(&self, threads: Option<usize>) -> Option<u32> {
        let q = &self.current;
        let mib = q.with_reports_bytes.div_ceil(1 << 20);
        (!self.changed_threads(threads)
            && !q.fits_with_reports()
            && mib <= Limits::LOCAL_MIB as usize)
            .then_some(mib as u32)
    }
    pub(super) fn changed_threads(&self, threads: Option<usize>) -> bool {
        threads.is_some_and(|n| n != self.current.threads)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn with_wide(
        mut self,
        tree: wsolver::navigation::Tree,
        method: Compact,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<Self, String> {
        let mib = self.current.with_reports_bytes.div_ceil(1 << 20);
        if !self.current.fits_with_reports()
            && mib > Limits::COMPACT_MIB as usize
            && mib <= WideStockPlan::MAX_MIB
            && method == Compact::Stock
            && self.current.requested == Mode::Physical
            && tree.spot().flop.is_some()
            && self.current.threads <= 16
        {
            self.wide = Some(crate::desktop::wide::Offer::new(
                tree,
                self.current.with_reports_bytes,
                cancel,
            )?);
        }
        Ok(self)
    }
}

// Keep keyboard focus on the same control when its label changes to Restore.
fn flop_button(ui: &Ui, area: Rect, title: &str) -> bool {
    let choice = keyed_button(ui, area, title, None, "compare threads");
    choice.widget_info(|| WidgetInfo::labeled(Role::Button, choice.enabled(), title));
    let held = |e: &Event| {
        matches!(
            e,
            Event::Key {
                key: Key::Enter | Key::Space,
                repeat: true,
                ..
            }
        )
    };
    choice.clicked() && !ui.input(|i| i.events.iter().any(held))
}

fn charge(ui: &Ui, r: Rect, name: &str, bytes: usize, fits: bool) {
    ui.painter().rect_filled(r, 12, WELL);
    let p = r.left_top() + vec2(18., 23.);
    heading(ui, p, name, 16., TEXT);
    let (status, color) = if fits {
        ("Fits", MINT)
    } else {
        ("Over limit", CORAL)
    };
    right(ui, pos2(r.right() - 18., p.y), status, 15., color);
    heading(
        ui,
        p + vec2(0., 36.),
        memory(bytes as f64 / 1048576.),
        25.,
        TEXT,
    );
    label(ui, p + vec2(0., 68.), format!("{bytes} bytes"), 14., MUTED);
    readout(ui, r, ("estimate", name), || {
        format!("{name}. {bytes} bytes. {status}.")
    });
}

fn guidance(q: CompactEstimate) -> String {
    let max = Limits::LOCAL_MIB as usize;
    let solve = q.with_reports_bytes.div_ceil(1 << 20);
    let live = q.live_bytes.div_ceil(1 << 20);
    if solve > max {
        return format!(
            "Reports need {solve} MiB, above the {max} MiB limit. Remove sizes or narrow the ranges."
        );
    }
    if live > max {
        let step = if q.fits_with_reports() {
            "Use Solve spot or Run guarded.".into()
        } else {
            format!("Set Memory to {solve} MiB for Solve spot or Run guarded.")
        };
        return format!("Start live exceeds the {max} MiB maximum. {step}");
    }
    if !q.fits_with_reports() {
        if solve == live {
            return format!(
                "Set Memory to at least {solve} MiB for either option, or narrow the ranges."
            );
        }
        return format!(
            "Set Memory to at least {solve} MiB for Solve spot or Run guarded, or {live} MiB for Start live."
        );
    }
    if !q.fits_live() {
        return format!(
            "Solve spot and Run guarded fit. Set Memory to at least {live} MiB for Start live."
        );
    }
    "Solve spot and Run guarded include reports. Start live keeps an extra result.".into()
}

fn work(ui: &Ui, p: Pos2, q: &CompactEstimate) {
    let (title, detail) = match q.chance {
        ChanceWork::River => (
            "River  ·  No thread pool".into(),
            "All five cards are on the board. Changing Threads cannot split this solve.".into(),
        ),
        ChanceWork::Forced => (
            "Forced runouts  ·  No thread pool".into(),
            "The solver caches the remaining showdowns. The budget still reserves space for the runouts.".into(),
        ),
        ChanceWork::Runouts { branches, betting, cards_per_branch, parallel, max_split_threads } => {
            let title = if parallel == 0 {
                format!("Serial walk  ·  0 of {branches} lines split")
            } else {
                format!("Next card  ·  {parallel} of {branches} lines split across threads")
            };
            let note = if parallel > 0 {
                "Threads can evaluate different next cards together. Later deals stay serial within each branch."
            } else if max_split_threads.is_none() {
                "After board setup, cards run one at a time. Even two threads would have too little work to split."
            } else if q.threads == 1 {
                "Cards run one at a time. Try 2 threads in Spot setup to split eligible lines."
            } else {
                "Cards run one at a time after setup. Fewer threads can leave enough work per thread to split a line."
            };
            (title,format!("{note}\nCard branches per line  ·  {cards_per_branch}       Lines with later bets  ·  {betting}"))
        }
    };
    heading(ui, p, title, 18., TEXT);
    paragraph(
        ui,
        Rect::from_min_size(p + vec2(0., 19.), vec2(720., 54.)),
        detail,
        MUTED,
    );
}

impl Quote {
    fn draw(&self, ui: &Ui, r: Rect, threads: &mut Option<usize>) {
        let at = |x, y| r.left_top() + vec2(x, y);
        let selected = self
            .alternative
            .is_some_and(|q| Some(q.threads) == *threads);
        let q = self
            .alternative
            .filter(|_| selected)
            .unwrap_or(self.current);
        let count = thread_count(q.threads);
        let storage = match (q.requested, q.storage) {
            (_, Mode::Suits) => "Equivalent suits shared",
            (Mode::Physical, _) => "Suits kept separate by choice",
            (Mode::Suits, _) => "Sharing requested · Suits kept separate",
        };
        let larger_pool = self
            .alternative
            .is_some_and(|alt| alt.threads > self.current.threads);
        let settings = format!(
            "{}   ·   {count} requested   ·   {} MiB limit   ·   {storage}",
            schedule_name(q.method),
            q.limit_bytes >> 20
        );
        label(ui, at(0., 53.), &settings, 15., TEXT);
        readout(
            ui,
            rect(r.left(), r.top() + 40., 720., 26.),
            "estimate settings",
            || settings.clone(),
        );
        charge(
            ui,
            rect(r.left(), r.top() + 80., 352., 114.),
            "Solve spot / Run guarded",
            q.with_reports_bytes,
            q.fits_with_reports(),
        );
        charge(
            ui,
            rect(r.left() + 368., r.top() + 80., 352., 114.),
            "Start live",
            q.live_bytes,
            q.fits_live(),
        );
        let advice = rect(r.left(), r.top() + 209., 720., 40.);
        let learned = memory(q.payload_bytes as f64 / 1048576.);
        let extra = memory(q.result_bytes as f64 / 1048576.);
        let mut message = guidance(q);
        #[cfg(target_os = "macos")]
        if self.wide.is_some() && !selected {
            message = format!(
                "Training alone needs {} MiB. Review a one-time allowance of {} MiB with reports.",
                q.training_bytes.div_ceil(1 << 20),
                q.with_reports_bytes.div_ceil(1 << 20)
            );
        }
        if larger_pool {
            message.push_str(&format!(
                "\nLearned tables  ·  {learned}       Extra live result  ·  {extra}"
            ));
        }
        paragraph(
            ui,
            advice,
            &message,
            if q.fits_live() { MUTED } else { GOLD },
        );
        readout(ui, advice, "memory guidance", || message.clone());
        work(ui, at(0., 259.), &q);
        let row = rect(r.left(), r.top() + 341., 720., 82.);
        ui.painter().rect_filled(row, 10, WELL);
        if let Some(other) = self.alternative {
            let candidate = if selected { self.current } else { other };
            if let ChanceWork::Runouts {
                branches, parallel, ..
            } = candidate.chance
            {
                let n = candidate.threads;
                let count = thread_count(n);
                let splits = format!("{count}  ·  {parallel} of {branches} lines split");
                let costs = format!(
                    "Solve spot {} bytes   ·   Start live {} bytes",
                    candidate.with_reports_bytes, candidate.live_bytes
                );
                heading(ui, at(16., 365.), &splits, 16., TEXT);
                label(ui, at(16., 397.), &costs, 14., MUTED);
                readout(
                    ui,
                    row.with_max_x(r.right() - 185.),
                    "thread comparison",
                    || format!("{splits}. {costs}"),
                );
                let title = if selected {
                    format!("Restore {count}")
                } else {
                    format!("Use {count}")
                };
                let area = rect(r.right() - 181., r.top() + 361., 164., 42.);
                let clicked = if larger_pool {
                    flop_button(ui, area, &title)
                } else {
                    button(ui, area, &title, None)
                };
                if clicked {
                    *threads = if selected { self.previous } else { Some(n) };
                    ui.ctx().request_discard("Updated draft threads");
                }
            }
        } else {
            heading(
                ui,
                at(16., 365.),
                format!("Learned tables  ·  {learned}"),
                16.,
                TEXT,
            );
            let detail = if q.storage == Mode::Suits {
                format!(
                    "Keeping suits separate would use {} for these tables.",
                    memory(q.physical_payload_bytes as f64 / 1048576.)
                )
            } else {
                format!(
                    "Start live reserves {extra} beyond the ordinary solve for a result you can browse."
                )
            };
            label(ui, at(16., 397.), detail, 14., MUTED);
        }
        let note = if larger_pool {
            "16 threads may speed up large flops on this Mac. They use more CPU and memory."
        } else if self.turn_trial {
            "Local M3 Max test · Fewer threads sometimes helped at the same split count. Some runs were slower."
        } else if matches!(q.chance, ChanceWork::Runouts { .. }) {
            "More splits may help or hurt speed."
        } else {
            "What if? locks can change the estimate."
        };
        let area = rect(r.left(), r.top() + 444., 720., 45.);
        let text = format!(
            "Local budget up to {} MiB. The app, allocator and system can need more memory.\n{note}",
            Limits::LOCAL_MIB
        );
        paragraph(ui, area, &text, MUTED);
        readout(ui, area, "solver budget", || text.clone());
        if let Some(n) = threads {
            heading(
                ui,
                at(0., 498.),
                format!(
                    "Draft updated  ·  Apply or Start live will use {}.",
                    thread_count(*n)
                ),
                15.,
                MINT,
            );
        }
    }
}

pub(super) fn show(ui: &Ui, r: Rect, result: &EstimateResult, threads: &mut Option<usize>) -> bool {
    heading(
        ui,
        r.left_top() + vec2(0., 16.),
        "Compact estimate",
        24.,
        TEXT,
    );
    let back = button(
        ui,
        rect(r.right() - 166., r.top(), 166., 34.),
        "Back to settings",
        None,
    );
    match result {
        Ok(Report::Compact(quote)) => quote.draw(ui, r, threads),
        Err(error) => {
            heading(
                ui,
                r.left_top() + vec2(0., 100.),
                "Could not estimate this spot",
                19.,
                CORAL,
            );
            paragraph(ui, rect(r.left(), r.top() + 130., 700., 130.), error, TEXT);
            paragraph(
                ui,
                rect(r.left(), r.top() + 280., 700., 70.),
                "Choose Back to settings to adjust limits, or Cancel to edit the spot. For a large tree, try fewer bet sizes or raises.",
                MUTED,
            );
        }
        _ => unreachable!(),
    }
    back
}
