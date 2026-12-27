mod table;

use super::*;
use results::number;
use wsolver::{
    Spot, Stop,
    postflop::sharing::Mode,
    reports::sizes::{Issue, MAX_SIZES, Options, Report, Row, Seat, Verdict},
};

const SAMPLE: &str = "50, 150, 285, 300";
const FIELD: &str = "Opening percentages";

pub(super) struct Comparison {
    seat: Seat,
    input: String,
    pub report: Option<Report<Method>>,
    pub original: Option<Draft>,
    detail: Option<usize>,
}

impl Default for Comparison {
    fn default() -> Self {
        Self {
            seat: Seat::Oop,
            input: SAMPLE.into(),
            report: None,
            original: None,
            detail: None,
        }
    }
}

impl Comparison {
    pub fn clear(&mut self) {
        self.report = None;
        self.detail = None;
        self.original = None;
    }

    pub fn run(
        &self,
        ctx: Context,
        spot: Spot,
        schedule: Method,
        share: bool,
    ) -> Result<Job, String> {
        let percentages = self
            .input
            .split(',')
            .map(|s| {
                let s = s.trim();
                s.strip_suffix('%')
                    .unwrap_or(s)
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|n| n.is_finite() && *n >= 1.)
                    .ok_or("Enter pot percentages of 1 or more, separated by commas.")
            })
            .take(MAX_SIZES + 1)
            .collect::<Result<Vec<_>, _>>()?;
        if percentages.len() > MAX_SIZES {
            return Err(format!("Compare up to {MAX_SIZES} sizes at once."));
        }
        let sharing = if share { Mode::Suits } else { Mode::Physical };
        Job::compare(
            ctx,
            spot,
            self.seat,
            percentages,
            Options {
                schedule,
                sharing,
                max_seconds: Options::default().max_seconds,
            },
        )
    }
}

impl Lab {
    pub(super) fn size_controls(&mut self, ui: &mut Ui, area: Rect) -> bool {
        panel(ui, area);
        let r = area.shrink(18.);
        let p = r.min;
        let mut form = ui.new_child(UiBuilder::new().max_rect(r));
        if self.job.is_some() {
            form.disable();
        }
        let ui = &mut form;
        heading(ui, p + vec2(0., 13.), "Compare sizes", 22., TEXT);
        let total = Options::default().max_seconds;
        right(
            ui,
            r.right_top() + vec2(0., 13.),
            format!("{total} s total   ·   Values in bb"),
            14.,
            MUTED,
        );
        label(ui, p + vec2(0., 46.), "Opening seat", 14., MUTED);
        label(
            ui,
            p + vec2(244., 46.),
            format!("Bet sizes (% pot)   ·   Up to {MAX_SIZES}   ·   Enter to run"),
            14.,
            MUTED,
        );
        let mut changed = false;
        let y = p.y + 60.;
        for (seat, name, x, w) in [
            (Seat::Oop, "OOP · first", 0., 97.),
            (Seat::Ip, "IP · after check", 104., 123.),
        ] {
            let active = self.sizes.seat == seat;
            if button(ui, rect(p.x + x, y, w, 34.), name, active.then_some(BLUE)) && !active {
                self.sizes.seat = seat;
                changed = true;
            }
        }
        let enter = ui.is_enabled()
            && ui.memory(|m| m.has_focus(ui.make_persistent_id(FIELD)))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let field = rect(p.x + 244., y, r.width() - 324., 34.);
        changed |= fields::input(ui, field, FIELD, &mut self.sizes.input, false);
        if button(ui, rect(r.right() - 73., y, 73., 34.), "Reset", None) {
            self.sizes.input = SAMPLE.into();
            changed = true;
        }
        if changed {
            self.reset();
            if self.sizes.input.len() > 128 {
                self.sizes.input.clear();
                self.error = Some("Use a shorter list. The pasted value was cleared.".into());
            }
        }
        let fixed = if self.sizes.seat == Seat::Oop {
            "IP"
        } else {
            "OOP"
        };
        let threshold = chips(self.draft.spot.allin_threshold * 100.);
        label(
            ui,
            p + vec2(0., 116.),
            format!(
                "{fixed} keeps its menu. Both players adapt. All-in threshold {threshold}% of stack."
            ),
            14.,
            MUTED,
        );
        ui.painter()
            .hline(r.x_range(), p.y + 136., Stroke::new(1., LINE));
        enter
    }

    pub(super) fn size_results(&mut self, ui: &mut Ui, area: Rect) {
        let r = area.shrink(18.);
        let r = r.with_min_y(r.top() + 151.);
        if let Some(e) = &self.error {
            heading(ui, r.min + vec2(0., 14.), "No comparison", 19., CORAL);
            paragraph(ui, r.with_min_y(r.top() + 44.), e, TEXT);
        } else if let Some(job) = &self.job {
            let checks = &self.trace.size_checks;
            let elapsed = job.started.elapsed().as_secs_f32();
            let title = if job.stopping() {
                "Stopping…"
            } else if checks.is_empty() {
                "Preparing…"
            } else {
                "Comparing sizes…"
            };
            heading(ui, r.min + vec2(0., 14.), title, 19., BLUE);
            right(
                ui,
                r.right_top() + vec2(0., 14.),
                format!("{elapsed:.1} s elapsed"),
                15.,
                TEXT,
            );
            label(
                ui,
                r.min + vec2(0., 50.),
                "Provisional rounds. A step in progress can finish after the time limit.",
                14.,
                MUTED,
            );
            for (i, check) in checks.iter().enumerate() {
                let y = r.top() + 82. + i as f32 * 30.;
                let request = if i == 0 {
                    "Current".into()
                } else {
                    format!("Request {i}")
                };
                heading(ui, pos2(r.left(), y), request, 15., TEXT);
                let Some(p) = check else {
                    label(
                        ui,
                        pos2(r.left() + 132., y),
                        "No measurement yet",
                        14.,
                        MUTED,
                    );
                    continue;
                };
                label(
                    ui,
                    pos2(r.left() + 132., y),
                    format!("Round {}", p.iterations),
                    14.,
                    TEXT,
                );
                right(
                    ui,
                    pos2(r.right(), y),
                    format!("Gap {}% pot", number(p.exploitability_pct, 6)),
                    15.,
                    MINT,
                );
            }
        } else if let Some(report) = &self.sizes.report {
            if let Some(i) = table::show(ui, r, report) {
                self.sizes.detail = Some(i);
            }
            if let Some(i) = self.sizes.detail {
                let (closed, use_row) = table::details(ui.ctx(), report, i);
                if closed {
                    self.sizes.detail = None;
                }
                if use_row {
                    let source = if report.seat == Seat::Oop {
                        "OOP size test"
                    } else {
                        "IP size test"
                    };
                    match Draft::new(source, report.rows[i].spot.clone()) {
                        Ok(draft) => {
                            self.sizes.original = Some(std::mem::replace(&mut self.draft, draft));
                            self.view = View::Single;
                            self.clear_result();
                            ui.ctx().request_discard("Use measured opening in lab");
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        } else {
            let steps = [
                (
                    "What changes when you bet more?",
                    "Run comparison to test one opening size at a time against the current menu. Raise rules, later streets and any separate all-in option stay the same.",
                ),
                (
                    "Read the starting value",
                    "EV is the average return from the start of the spot, including when IP never gets to open. Compare the intervals to see whether the difference is clear.",
                ),
                (
                    "Try one menu",
                    "Choose View on a measured row to see the exact bets and load them for a fresh single solve. Study stays unchanged.",
                ),
            ];
            for (i, (title, body)) in steps.into_iter().enumerate() {
                let y = r.top() + 20. + i as f32 * r.height() / 3.;
                heading(
                    ui,
                    pos2(r.left(), y),
                    title,
                    18.,
                    if i == 0 { TEXT } else { MINT },
                );
                paragraph(ui, r.with_min_y(y + 21.), body, MUTED);
            }
        }
    }
}
