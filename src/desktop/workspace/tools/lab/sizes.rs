mod add;
mod simplify;
mod table;

use super::*;
use results::number;
use wsolver::{
    Spot, Stop,
    postflop::sharing::Mode,
    reports::sizes::{Issue, MAX_SIZES, Options, Report, Row, Seat, Simplification, Verdict},
};

const SAMPLE: &str = "50, 150, 285, 300";
const FIELD: &str = "Opening percentages";
const LOSS: &str = "Maximum loss";
const TIME: &str = "Total seconds";

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Task {
    Compare,
    Simplify,
    Add,
}

pub(super) enum Output {
    Addition(add::Report),
    Comparison(Report<Method>),
    Advice(Simplification<Method>),
}

pub(super) struct Comparison {
    seat: Seat,
    input: String,
    pub task: Task,
    extra: add::Inputs,
    loss: String,
    seconds: String,
    page: usize,
    pub report: Option<Output>,
    pub original: Option<Draft>,
    pub detail: Option<usize>,
}

impl Default for Comparison {
    fn default() -> Self {
        Self {
            seat: Seat::Oop,
            input: SAMPLE.into(),
            task: Task::Compare,
            extra: add::Inputs::default(),
            loss: "0.1".into(),
            seconds: Options::default().max_seconds.to_string(),
            page: 0,
            report: None,
            original: None,
            detail: None,
        }
    }
}

impl Comparison {
    pub fn clear(&mut self) {
        self.invalidate();
        self.original = None;
    }

    pub fn invalidate(&mut self) {
        self.report = None;
        self.detail = None;
        self.page = 0;
    }

    pub fn run(
        &self,
        ctx: Context,
        spot: Spot,
        schedule: Method,
        share: bool,
    ) -> Result<Job, String> {
        let mut options = Options {
            schedule,
            sharing: if share { Mode::Suits } else { Mode::Physical },
            max_seconds: Options::default().max_seconds,
        };
        if self.task == Task::Add {
            return self.extra.run(ctx, spot, self.seat, options);
        }
        if self.task == Task::Simplify {
            let loss = self
                .loss
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.)
                .ok_or("Enter a maximum loss in bb of 0 or more, such as 0.1.")?;
            options.max_seconds = self
                .seconds
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|n| *n > 0. && *n <= options.max_seconds)
                .ok_or("Choose a total time above 0 and up to 60 seconds.")?;
            return Job::simplify(ctx, spot, self.seat, loss, options);
        }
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
        Job::compare(ctx, spot, self.seat, percentages, options)
    }
}

impl Lab {
    pub(super) fn size_controls(&mut self, ui: &mut Ui, area: Rect) -> bool {
        panel(ui, area);
        let r = area.shrink(18.);
        let p = r.min;
        let mut form = ui.new_child(UiBuilder::new().max_rect(r));
        if self.job.is_some() || self.details || self.sizes.detail.is_some() {
            form.disable();
        }
        let ui = &mut form;
        let mut changed = false;
        for (task, x, title) in [
            (Task::Compare, 0., "Compare sizes"),
            (Task::Simplify, 146., "Simplify sizes"),
            (Task::Add, 292., "Test an extra size"),
        ] {
            let active = self.sizes.task == task;
            if button(
                ui,
                rect(p.x + x, p.y - 3., 140., 32.),
                title,
                active.then_some(BLUE),
            ) && !active
            {
                self.sizes.task = task;
                changed = true;
            }
        }
        label(ui, p + vec2(0., 46.), "Opening seat", 14., MUTED);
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
            && ui.memory(|m| {
                [FIELD, LOSS, TIME]
                    .iter()
                    .chain(add::FIELDS.iter())
                    .any(|name| m.has_focus(ui.make_persistent_id(*name)))
            })
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if self.sizes.task == Task::Add {
            changed |= self.extra_controls(ui, r);
        } else if self.sizes.task == Task::Simplify {
            changed |= self.simplify_controls(ui, r);
        } else {
            let total = Options::default().max_seconds;
            right(
                ui,
                r.right_top() + vec2(0., 13.),
                format!("{total} s total   ·   Values in bb"),
                14.,
                MUTED,
            );
            label(
                ui,
                p + vec2(244., 46.),
                format!("Bet sizes (% pot)   ·   Up to {MAX_SIZES}   ·   Enter to run"),
                14.,
                MUTED,
            );
            let field = rect(p.x + 244., y, r.width() - 324., 34.);
            changed |= fields::input(ui, field, FIELD, &mut self.sizes.input, false);
            if button(ui, rect(r.right() - 73., y, 73., 34.), "Reset", None) {
                self.sizes.input = SAMPLE.into();
                changed = true;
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
        }
        if changed {
            self.reset();
            for field in [
                &mut self.sizes.input,
                &mut self.sizes.loss,
                &mut self.sizes.seconds,
                &mut self.sizes.extra.a,
                &mut self.sizes.extra.b,
                &mut self.sizes.extra.floor,
            ] {
                if field.len() > 128 {
                    field.clear();
                    self.error = Some("Use a shorter entry. The pasted value was cleared.".into());
                }
            }
            ui.ctx().request_discard("Changed size settings");
        }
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
            let offset = checks.len().saturating_sub(9);
            for (i, check) in checks.iter().enumerate().skip(offset) {
                let y = r.top() + 82. + (i - offset) as f32 * 30.;
                let request = if self.sizes.task == Task::Simplify {
                    simplify::title(i)
                } else if i == 0 {
                    "Current".into()
                } else if self.sizes.task == Task::Add {
                    if i == 1 { "Bet A" } else { "Bet B" }.into()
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
            let selected = match report {
                Output::Addition(report) => add::show(ui, r, report),
                Output::Comparison(report) => table::show(ui, r, report),
                Output::Advice(report) => simplify::show(ui, r, report, &mut self.sizes.page),
            };
            if let Some(i) = selected {
                self.sizes.detail = Some(i);
            }
            if let Some(i) = self.sizes.detail {
                let (closed, use_row) = table::details(ui.ctx(), report, i);
                if closed {
                    self.sizes.detail = None;
                }
                if use_row {
                    let (source, spot) = match report {
                        Output::Addition(report) => (
                            ["OOP extra bet", "IP extra bet"][report.seat as usize],
                            &report.rows[i].spot,
                        ),
                        Output::Comparison(report) => (
                            ["OOP size test", "IP size test"][report.seat as usize],
                            &report.rows[i].spot,
                        ),
                        Output::Advice(report) => (
                            ["OOP menu test", "IP menu test"][report.seat as usize],
                            &report.rows[i].spot,
                        ),
                    };
                    match Draft::new(source, spot.clone()) {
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
            let guide = match self.sizes.task {
                Task::Add => add::GUIDE,
                Task::Simplify => simplify::GUIDE,
                Task::Compare => steps,
            };
            for (i, (title, body)) in guide.into_iter().enumerate() {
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

pub(super) fn preview(
    tree: &wsolver::navigation::Tree,
    cards: usize,
) -> Result<[String; 2], String> {
    use wsolver::navigation::{Decision, Kind};
    let spot = tree.spot();
    let (oop, ip) = match cards {
        3 => (spot.flop.as_ref(), &spot.flop_ip),
        4 => (spot.turn.as_ref(), &spot.turn_ip),
        _ => (Some(&spot.river), &spot.river_ip),
    };
    let oop = oop.ok_or("Missing opening menu.")?;
    let describe = |node: &Decision, fixed: bool| {
        node.choices
            .iter()
            .map(|c| {
                let mut label = study_action(&c.action, c.column).0;
                if c.action.kind == Kind::AllIn {
                    label.push_str(if fixed { " (fixed)" } else { " (from bet)" });
                }
                label
            })
            .collect::<Vec<_>>()
            .join(" · ")
    };
    Ok([
        describe(&tree.decisions()[0], oop.allin),
        describe(tree.decision(&["check"])?, ip.as_ref().unwrap_or(oop).allin),
    ])
}
