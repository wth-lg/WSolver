//! Two fresh strategies for this exact board and action history.
mod hands;
mod moves;
mod scores;
use super::*;
use crate::desktop::deal;
use std::sync::Mutex;
use wsolver::{
    postflop::update::METHODS,
    three::physical::methods::{Comparison, Progress},
};

enum Stage {
    Choose,
    Running(Job<Comparison>, Arc<Mutex<Option<Progress>>>),
    Problem(String),
    Ready(Box<Comparison>),
}

pub(super) struct Page {
    study: Study,
    selected: usize,
    stage: Stage,
    view: View,
}

enum View {
    Scores,
    Moves,
    Hands(hands::Page),
}

fn focus(ui: &Ui, s: &str) {
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(s)));
    ui.ctx().request_discard("Change method comparison");
}

fn goal(p: f64) -> String {
    if p == 0. {
        "No gain target".into()
    } else if (0.00001..100000.).contains(&p) {
        format!("Goal {p}% of pot")
    } else {
        format!("Goal {} of pot", deal::gap(p))
    }
}

fn escape(ui: &Ui) -> bool {
    ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
}

impl Page {
    pub(super) fn new(ui: &Ui, source: &Study, sol: &Solution) -> Self {
        let mut study = source.clone();
        let p = &sol.profile;
        let held = p.game().profile_bytes() + (p.analysis_bytes() - p.evaluation_bytes());
        study.memory_mib = study.memory_mib.saturating_sub(held.div_ceil(1 << 20));
        let suggestion = if study.method == "pdcfr-plus" {
            "pcfr-plus"
        } else {
            "pdcfr-plus"
        };
        let selected = METHODS.iter().position(|m| m.2 == suggestion).unwrap();
        focus(
            ui,
            if study.memory_mib == 0 {
                "Back to play"
            } else {
                "Compare both"
            },
        );
        Self {
            study,
            selected,
            stage: Stage::Choose,
            view: View::Scores,
        }
    }

    fn start(&self, ui: &Ui, step: &Step) -> Stage {
        let study = self.study.clone();
        let key = METHODS[self.selected].2;
        let (node, cards, ctx) = (step.id, step.board.clone(), ui.ctx().clone());
        let progress = Arc::new(Mutex::new(None));
        let view = progress.clone();
        match Job::start(ctx.clone(), move |stop, _| {
            study.compare_at(node, &cards, key, stop, |p| {
                *view.lock().unwrap() = Some(p);
                ctx.request_repaint();
            })
        }) {
            Ok(job) => Stage::Running(job, progress),
            Err(e) => Stage::Problem(e),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        gap: f32,
        step: &Step,
        node: Node<'_>,
    ) -> bool {
        if let Stage::Running(job, _) = &self.stage
            && let Some(done) = job.poll()
        {
            self.stage = match done {
                Ok(c) => Stage::Ready(Box::new(c)),
                Err(_) if job.stopping() => {
                    Stage::Problem("Comparison stopped. Your original result is still open.".into())
                }
                Err(e) => Stage::Problem(e),
            };
            focus(ui, "Back to play");
        }
        if let Stage::Ready(c) = &self.stage {
            match &mut self.view {
                View::Hands(page) => {
                    if page.show(ui, r, c, node) {
                        self.view = View::Moves;
                        focus(ui, "Compare hands");
                    }
                    return false;
                }
                View::Moves => {
                    match moves::show(ui, r, gap, step, node, c) {
                        moves::Exit::Scores => {
                            self.view = View::Scores;
                            focus(ui, "Compare actions");
                        }
                        moves::Exit::Hands => {
                            self.view = View::Hands(hands::Page::new(c));
                            focus(ui, "Back to actions");
                        }
                        moves::Exit::Stay => {}
                    }
                    return false;
                }
                View::Scores => {}
            }
        }
        let split = r.left() + (r.width() * 0.417).min(492.);
        let left = r.with_max_x(split);
        let right = r.with_min_x(split + gap);
        panel(ui, left);
        panel(ui, right);
        let (l, r) = (left.shrink(20.), right.shrink(20.));
        let (x, y, w) = (r.left(), r.top(), r.width());
        let base = METHODS.iter().find(|m| m.2 == self.study.method).unwrap().1;
        self.choices(ui, l, step, node.actor().unwrap() + 1, base);
        let chosen = METHODS[self.selected].1;
        let b = rect(r.right() - 135., y, 135., 38.);
        if let Stage::Running(job, p) = &self.stage {
            let stop = if job.stopping() {
                "Stopping…"
            } else {
                "Stop comparison"
            };
            if button(ui, b, stop, None) || escape(ui) {
                job.stop();
            }
            let status = *p.lock().unwrap();
            let (title, text) = match status {
                None => (
                    "Preparing studies".into(),
                    "Checking both memory estimates.".into(),
                ),
                Some(p) => {
                    let name = [base, chosen][p.index];
                    let row = p.measurement.map_or_else(
                        || "Checking this game…".into(),
                        |m| {
                            format!(
                                "Round {}   ·   Largest gain {} of pot",
                                m.round,
                                deal::gap(m.worst_pct)
                            )
                        },
                    );
                    (format!("{} of 2   ·   {name}", p.index + 1), row)
                }
            };
            heading(ui, pos2(x, y + 19.), &title, 22., TEXT);
            paragraph(ui, r.with_min_y(y + 73.), &text, MINT);
            let limit = format!("Round limit for this run   ·   {}", self.study.rounds);
            label(ui, pos2(x, y + 145.), &limit, 15., MUTED);
            let rail = rect(x, y + 170., w, 7.);
            ui.painter().rect_filled(rail, 3, WELL);
            if let Some(m) = status.and_then(|v| v.measurement) {
                ui.painter().rect_filled(
                    rail.with_max_x(x + w * m.round as f32 / self.study.rounds as f32),
                    3,
                    MINT,
                );
            }
            let note = "Each method can finish early when it meets the accuracy goal. Your original study stays open.";
            paragraph(ui, r.with_min_y(y + 209.), note, MUTED);
            readout(ui, r.with_max_x(b.left() - 6.), "method progress", || {
                format!("{title}. {text}. {limit}. {note}")
            });
            return false;
        }
        if button(ui, b, "Back to play", None) || escape(ui) {
            return true;
        }
        if let Stage::Ready(c) = &self.stage {
            scores::show(ui, r, c, &self.study);
            if button(
                ui,
                rect(x, r.bottom() - 44., w, 44.),
                "Compare actions",
                Some(MINT),
            ) {
                self.view = View::Moves;
                focus(ui, "Back to scores");
            }
            return false;
        }
        if self.study.memory_mib == 0 {
            let title = "More memory needed";
            let note = "The open result leaves less than 1 MiB for another solve. Go back to play, then choose Summary and Back to setup. Increase Memory in Solver or try a smaller study.";
            heading(ui, pos2(x, y + 19.), title, 22., GOLD);
            paragraph(ui, r.with_min_y(y + 65.), note, TEXT);
            readout(ui, r.with_min_y(y + 55.), "comparison budget", || {
                format!("{title}. {note}")
            });
            return false;
        }
        heading(ui, pos2(x, y + 19.), "Will the play change?", 22., TEXT);
        let goal = goal(self.study.target_pct);
        let clock = self
            .study
            .time_ms
            .map_or_else(String::new, |ms| format!("   ·   {ms} ms per solve"));
        let limits = format!("{goal}   ·   Up to {} rounds{clock}", self.study.rounds);
        let setup = format!(
            "Up to {} workers   ·   {} MiB available beside your open study",
            self.study.workers, self.study.memory_mib
        );
        let rows=[
            ("Same situation",format!("Run {base} and {chosen} from the start. The cards, ranges, bets and any fixed moves stay the same.")),
            ("Same limits",format!("{limits}\n{setup}")),
            ("Check the accuracy first","Look at how much one player could still gain against both opponents. Less is better. Different strategies can earn similar returns.".into())
        ];
        let h = ((r.height() - 192.) / 3.).min(127.);
        for (i, (title, note)) in rows.iter().enumerate() {
            let top = y + 66. + i as f32 * h;
            heading(ui, pos2(x, top + 10.), title, 17., BLUE);
            let line = rect(x, top + 30., w, h - 30.);
            paragraph(ui, line, note, MUTED);
            readout(ui, line.with_min_y(top), ("about method", i), || {
                format!("{title}. {note}")
            });
        }
        if let Stage::Problem(e) = &self.stage {
            let problem = rect(x, y + 65. + 3. * h, w, r.height() - 122. - 3. * h);
            paragraph(ui, problem, e, GOLD);
            readout(ui, problem, "comparison problem", || e.clone());
        }
        if button(
            ui,
            rect(x, r.bottom() - 45., w, 45.),
            "Compare both",
            Some(MINT),
        ) {
            self.stage = self.start(ui, step);
            focus(
                ui,
                if matches!(self.stage, Stage::Running(..)) {
                    "Stop comparison"
                } else {
                    "Back to play"
                },
            );
        }
        false
    }

    fn choices(&mut self, ui: &Ui, r: Rect, step: &Step, seat: usize, base: &str) {
        let (x, y, w) = (r.left(), r.top(), r.width());
        heading(ui, pos2(x, y + 18.), "Second opinion", 23., TEXT);
        right(
            ui,
            pos2(r.right(), y + 18.),
            format!("Seat {seat}"),
            16.,
            MINT,
        );
        let context = rect(x, y + 54., w, 106.);
        ui.painter().rect_filled(context, 10, rgb(19, 63, 61));
        for (i, c) in step.board.iter().enumerate() {
            card(ui, rect(x + 17. + i as f32 * 47., y + 66., 40., 55.), *c);
        }
        deal::fit(
            ui,
            context.shrink(15.).with_min_y(y + 124.),
            &step.label,
            15.,
            TEXT,
        );
        let source = format!("Your study   ·   {base}");
        heading(ui, pos2(x, y + 192.), &source, 18., TEXT);
        if self.study.memory_mib == 0 {
            readout(ui, r.with_max_y(y + 208.), "method here", || {
                format!(
                    "Seat {seat}. Board {}. {}. {source}",
                    card_names(&step.board),
                    step.label
                )
            });
            return;
        }
        label(ui, pos2(x, y + 228.), "Compare with", 15., MUTED);
        readout(ui, r.with_max_y(y + 240.), "methods here", || {
            format!(
                "Second opinion. Seat {seat}. Board {}. {}. {source}. Compare with",
                card_names(&step.board),
                step.label
            )
        });
        let (col, h) = ((w + 10.) / 2., ((r.height() - 242.) / 4.).min(67.));
        for (k, (i, &(_, name, _))) in METHODS
            .iter()
            .enumerate()
            .filter(|(_, m)| m.2 != self.study.method)
            .enumerate()
        {
            let b = rect(
                x + (k % 2) as f32 * col,
                y + 249. + (k / 2) as f32 * h,
                col - 10.,
                h - 10.,
            );
            let selected = i == self.selected;
            if matches!(self.stage, Stage::Running(..)) {
                if selected {
                    ui.painter().rect_filled(b, 8, rgb(19, 63, 61));
                    outline(ui, b, 8, MINT);
                }
                ui.painter().text(
                    b.center(),
                    Align2::CENTER_CENTER,
                    name,
                    bold(14.),
                    if selected { MINT } else { MUTED },
                );
                continue;
            }
            let pick = button_response(ui, b, name, selected.then_some(MINT));
            pick.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, name));
            ui.ctx()
                .accesskit_node_builder(pick.id, |node| node.set_selected(selected));
            if pick.clicked() && !selected {
                self.selected = i;
                self.stage = Stage::Choose;
                ui.ctx().request_discard("Show the selected rule");
            }
        }
    }
}
