//! Quote both Study routes from one bounded layout. Only the numbers leave the worker.
use super::{Compact, EstimateResult, Report, memory, schedule_name};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::postflop::{ChanceWork, CompactEstimate, Preflight, sharing::Mode};

pub struct Quote {
    current: CompactEstimate,
    alternative: Option<CompactEstimate>,
}

impl Quote {
    pub(super) fn new(plan: &Preflight, method: Compact) -> Result<Self, String> {
        let current = plan.estimate(method.schedule())?;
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
                    if let ChanceWork::Runouts { parallel, .. } = candidate.chance
                        && parallel > best
                    {
                        best = parallel;
                        alternative = Some(candidate);
                    }
                }
            }
        }
        Ok(Self {
            current,
            alternative,
        })
    }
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
}

fn guidance(q: CompactEstimate) -> String {
    if !q.fits_with_reports() {
        let need = q.with_reports_bytes.div_ceil(1 << 20);
        if need > 1536 {
            return "Both exceed the largest limit. Try narrower ranges or fewer bet and raise sizes.".into();
        }
        return format!(
            "Try a {need} MiB limit for Solve spot, or use narrower ranges and fewer sizes."
        );
    }
    if !q.fits_live() {
        return "Choose Apply then Solve spot to stay within this limit. Live needs an extra result in memory.".into();
    }
    "Solve spot includes the reports. Start live keeps training and an extra result in memory."
        .into()
}

fn work(ui: &Ui, p: Pos2, q: CompactEstimate) {
    let (title, detail) = match q.chance {
        ChanceWork::River => (
            "River  ·  No thread pool".into(),
            "The board is complete. There are no cards to split across threads.".into(),
        ),
        ChanceWork::Forced => (
            "Forced runouts  ·  No thread pool".into(),
            "The solver caches the remaining showdowns. The budget still reserves space for the runouts.".into(),
        ),
        ChanceWork::Runouts { branches, betting, cards_per_branch, parallel, .. } => {
            let title = if parallel == 0 {
                format!("Serial walk  ·  0 of {branches} next-card lines split")
            } else {
                format!("{parallel} of {branches} next-card lines split across threads")
            };
            let note = if parallel == 0 {
                "The solver builds boards with a pool, then visits cards one at a time."
            } else {
                "Threads can share the next card's work. Deeper deals run one card at a time."
            };
            (title,format!("{note}\n{cards_per_branch} card branches per line after suit handling. {betting} lines allow later bets."))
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
        let storage = match (q.requested, q.storage) {
            (_, Mode::Suits) => "Equivalent suits shared",
            (Mode::Physical, _) => "Suits kept separate by choice",
            (Mode::Suits, _) => "Sharing requested · Suits kept separate",
        };
        label(
            ui,
            at(0., 53.),
            format!(
                "{}   ·   {} threads   ·   {} MiB limit   ·   {storage}",
                schedule_name(q.method),
                q.threads,
                q.limit_bytes >> 20
            ),
            15.,
            TEXT,
        );
        charge(
            ui,
            rect(r.left(), r.top() + 80., 352., 114.),
            "Solve spot",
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
        paragraph(
            ui,
            rect(r.left(), r.top() + 209., 720., 40.),
            guidance(q),
            if q.fits_live() { MUTED } else { GOLD },
        );
        work(ui, at(0., 265.), q);
        if let Some(other) = self.alternative {
            let candidate = if selected { self.current } else { other };
            if let ChanceWork::Runouts {
                branches, parallel, ..
            } = candidate.chance
            {
                let row = rect(r.left(), r.top() + 341., 720., 82.);
                ui.painter().rect_filled(row, 10, WELL);
                let n = candidate.threads;
                heading(
                    ui,
                    at(16., 365.),
                    format!("{n} threads split {parallel} of {branches} lines"),
                    16.,
                    TEXT,
                );
                label(
                    ui,
                    at(16., 397.),
                    format!(
                        "Solve spot {}   ·   Start live {}",
                        memory(candidate.with_reports_bytes as f64 / 1048576.),
                        memory(candidate.live_bytes as f64 / 1048576.)
                    ),
                    14.,
                    MUTED,
                );
                let title = if selected {
                    format!("Restore {n} threads")
                } else {
                    format!("Use {n} threads")
                };
                if button(
                    ui,
                    rect(r.right() - 181., r.top() + 361., 164., 42.),
                    &title,
                    None,
                ) {
                    *threads = (!selected).then_some(n);
                    ui.ctx().request_discard("Updated draft threads");
                }
            }
        }
        paragraph(
            ui,
            rect(r.left(), r.top() + 444., 720., 45.),
            "The limit covers solver data. The app can use more memory. Splitting work does not guarantee a faster solve.",
            MUTED,
        );
        if let Some(n) = threads {
            heading(
                ui,
                at(0., 498.),
                format!("Draft updated  ·  Apply or Start live will use {n} threads."),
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
                "Check the settings or cancel to edit the spot. For a large tree, try fewer bet sizes or raises.",
                MUTED,
            );
        }
        _ => unreachable!(),
    }
    back
}
