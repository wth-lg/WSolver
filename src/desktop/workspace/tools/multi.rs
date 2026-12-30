mod accuracy;
mod all_in;
mod editor;
mod impact;
mod job;
mod library;
mod matrix;
mod overview;
mod predict;
mod rates;
mod river;
mod sizing;
mod summary;
mod walk;
use std::sync::Arc;

use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
use job::Job;
use wsolver::{
    from_json,
    three::physical::{
        Adaptive, Measurement, Stop,
        study::{EXAMPLE, Study},
    },
};

type Solution = wsolver::three::physical::Solution<Adaptive>;

pub(super) struct Workspace {
    accuracy: Option<Box<accuracy::Lesson>>,
    sizing: Option<Box<sizing::Lesson>>,
    river: Option<river::Lesson>,
    all_in: Option<all_in::Pair>,
    challenge: predict::Challenge,
    shelf: Option<library::Shelf>,
    example: Option<usize>,
    editor: Option<editor::Editor>,
    draft: Study,
    overview: overview::Ranges,
    job: Option<Job<job::Solved>>,
    result: Option<job::Solved>,
    before: Option<impact::Before>,
    compare: bool,
    walk: Option<walk::Walk>,
    error: Option<String>,
}

fn example(i: usize) -> Study {
    let json = [
        EXAMPLE,
        include_str!("../../../../examples/three-study-turn.json"),
        include_str!("../../../../examples/three-study-river.json"),
        include_str!("../../../../examples/three-study-wide.json"),
    ][i];
    let mut study: Study = from_json(json.as_bytes()).expect("bundled study");
    study.method = "pdcfr-plus".into();
    study
}

impl Default for Workspace {
    fn default() -> Self {
        let draft = example(0);
        Self {
            challenge: Default::default(),
            shelf: None,
            accuracy: None,
            sizing: None,
            river: None,
            all_in: None,
            example: Some(0),
            editor: None,
            overview: overview::Ranges::new(&draft),
            draft,
            job: None,
            result: None,
            before: None,
            compare: false,
            walk: None,
            error: None,
        }
    }
}

impl Workspace {
    pub(super) fn lesson_notice(&self) -> Option<&'static str> {
        if self.accuracy.is_some() {
            Some("Resume your accuracy lesson where you left it.")
        } else if self.sizing.is_some() {
            Some("Resume your sizing lesson where you left it.")
        } else if self.river.is_some() {
            Some("Resume your river lesson where you left it.")
        } else if self.all_in.is_some() {
            Some("Resume your all-in lesson where you left it.")
        } else if self.editor.is_some() || self.shelf.is_some() {
            Some("Return to your draft. Finish editing to open the lesson.")
        } else if self.job.is_some() {
            Some("Resume your study. Finish or stop it first.")
        } else if self.result.is_some() {
            Some("Resume your result. Choose Back to setup for the lesson.")
        } else {
            None
        }
    }

    pub(super) fn open_accuracy(&mut self) {
        self.accuracy = Some(Box::default());
    }

    pub(super) fn open_sizing(&mut self) {
        self.sizing = Some(Box::default());
    }

    pub(super) fn open_river(&mut self) {
        self.river = Some(Default::default());
    }

    pub(super) fn open_all_in(&mut self) {
        self.all_in = Some(Default::default());
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(report) => {
                    self.challenge.reveal(&report.solution);
                    self.result = Some(report);
                }
                Err(e) => self.error = Some(e),
            }
        }
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("three-seat-study").max_rect(body));
        if self.editor.is_none()
            && let Some(lesson) = &mut self.accuracy
        {
            match lesson.show(ui, body, gap) {
                accuracy::View::Stay => {}
                accuracy::View::Edit(study) => {
                    self.editor = Some(editor::Editor::new(&study));
                    ui.ctx()
                        .request_discard("Review the selected accuracy setup");
                }
                accuracy::View::Close => {
                    self.accuracy = None;
                    let target = if self.example == Some(3) {
                        "Solve study"
                    } else {
                        "Accuracy lesson"
                    };
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
                    ui.ctx().request_discard("Return from the accuracy lesson");
                }
            }
            return;
        }
        if self.editor.is_none()
            && let Some(lesson) = &mut self.sizing
        {
            match lesson.show(ui, body, gap) {
                sizing::View::Stay => {}
                sizing::View::Close => {
                    self.sizing = None;
                    let focus = if self.example == Some(3) {
                        "Solve study"
                    } else {
                        "Sizing lesson"
                    };
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                    ui.ctx().request_discard("Return from the sizing lesson");
                }
                sizing::View::Edit => {
                    self.editor = Some(editor::Editor::new(&lesson.study()));
                    ui.ctx().request_discard("Check the lesson setup");
                }
            }
            return;
        }
        if let Some(lesson) = &mut self.river {
            if lesson.show(ui, body, gap) {
                self.river = None;
                let target = if self.example == Some(3) {
                    "Solve study"
                } else {
                    "River lesson"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
                ui.ctx().request_discard("Return from the river lesson");
            }
            return;
        }
        if self.editor.is_none()
            && self.walk.is_none()
            && let Some(pair) = &mut self.all_in
        {
            if let Some(choice) = all_in::show(ui, body, gap, pair) {
                if let all_in::Exit::Explore(i, hero) = choice {
                    self.walk = pair.explore(i, hero);
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Both boards")));
                    ui.ctx().request_discard("Inspect the hand on this board");
                    return;
                }
                self.all_in = None;
                let focus = if let Some(study) = choice.load() {
                    self.accept(study);
                    "Solve study"
                } else {
                    "All-in lesson"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                ui.ctx().request_discard("Return from the all-in lesson");
            }
            return;
        }
        if self.editor.is_none()
            && let Some(w) = &mut self.walk
        {
            let origin = if self.all_in.is_some() {
                walk::Origin::Pair
            } else {
                walk::Origin::Study(&self.draft)
            };
            match w.show(ui, body, gap, origin) {
                Some(walk::Finish::Compare(rule)) => {
                    let mut study = self.active_study();
                    study.locks.push(rule);
                    self.accept(study);
                    self.compare = true;
                    self.solve(ui);
                    ui.ctx().request_discard("Compare the fold rule");
                }
                Some(walk::Finish::Review(rule)) => {
                    let from_sizes = w.reviewing_sizes();
                    let mut draft = self.active_study();
                    draft.locks.push(rule);
                    self.editor = Some(if from_sizes {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Done")));
                        editor::Editor::review_sizes(&draft)
                    } else {
                        editor::Editor::new(&draft)
                    });
                    ui.ctx().request_discard("Check the new strategy lock");
                }
                Some(walk::Finish::Summary) => {
                    self.walk = None;
                    let target = if let Some(pair) = &self.all_in {
                        ui.make_persistent_id(pair.focus())
                    } else {
                        self.challenge.focus(ui)
                    };
                    ui.memory_mut(|m| m.request_focus(target));
                    ui.ctx().request_discard("Return to the three-way result");
                }
                None => {}
            }
            return;
        }
        if let Some(shelf) = &mut self.shelf {
            if let Some(done) = shelf.show(ui, body, gap, &self.draft) {
                match done {
                    library::Exit::Review(i) => {
                        self.editor = Some(editor::Editor::new(shelf.get(i)))
                    }
                    library::Exit::Import(s) => self.editor = Some(editor::Editor::new(&s)),
                    library::Exit::Back => {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Saved setups")))
                    }
                }
                self.shelf = None;
                ui.ctx().request_discard("Return from saved setups");
            }
            return;
        }
        if let Some(ed) = &mut self.editor {
            if let Some(done) = ed.show(ui, body, gap) {
                if let editor::Finish::Use(study) = done {
                    self.accept(*study);
                }
                self.editor = None;
                let focus = self.walk.as_ref().map_or(
                    if self.accuracy.is_some() {
                        "Edit this study"
                    } else if self.sizing.is_some() {
                        "Edit example"
                    } else {
                        "Edit setup"
                    },
                    walk::Walk::editor_return,
                );
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                ui.ctx().request_discard("Return to three-way setup");
            }
            return;
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.375).clamp(340., 428.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let left = left.shrink(17.);
        self.setup(ui, left);
        let r = right.shrink(23.);
        if let Some(report) = &self.result {
            let solution = &report.solution;
            if self.compare
                && let Some(before) = &mut self.before
            {
                before.show(ui, r, report, &self.draft);
            } else if self.challenge.showing() {
                if let Some(index) = self.challenge.review(ui, r, solution) {
                    self.walk = Some(walk::Walk::new(
                        ui,
                        solution,
                        self.draft.memory_mib,
                        Some(index),
                    ));
                }
            } else if summary::result(ui, r, report, &self.draft) {
                self.walk = Some(walk::Walk::new(ui, solution, self.draft.memory_mib, None));
            }
        } else if let Some(job) = &self.job {
            summary::progress(ui, r, job, self.draft.rounds);
        } else {
            if self.example == Some(3) {
                self.challenge.ask(ui, r);
                summary::limits(ui, r, &self.draft, self.error.as_deref());
            } else {
                summary::intro(
                    ui,
                    r,
                    &self.draft,
                    self.error.as_deref(),
                    self.overview.lesson.as_deref(),
                );
            }
            if self.example != Some(3)
                && button(
                    ui,
                    rect(r.right() - 453., r.bottom() - 101., 145., 38.),
                    "Accuracy lesson",
                    None,
                )
            {
                self.open_accuracy();
                ui.ctx()
                    .request_discard("Compare the play with pocket queens");
            }
            if self.example != Some(3)
                && button(
                    ui,
                    rect(r.right() - 299., r.bottom() - 101., 145., 38.),
                    "Sizing lesson",
                    None,
                )
            {
                self.open_sizing();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Bet 3 bb")));
                ui.ctx().request_discard("Predict which bet to keep");
            }
            if self.example != Some(3)
                && button(
                    ui,
                    rect(r.right() - 145., r.bottom() - 101., 145., 38.),
                    "River lesson",
                    None,
                )
            {
                self.open_river();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("More clubs")));
                ui.ctx().request_discard("Predict the river");
            }
            if button(
                ui,
                rect(r.right() - 145., r.bottom() - 58., 145., 38.),
                "All-in lesson",
                Some(BLUE),
            ) {
                self.open_all_in();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Open turn")));
                ui.ctx().request_discard("Compare the flop and turn");
            }
            if button(
                ui,
                rect(r.right() - 145., r.top(), 145., 35.),
                "Saved setups",
                None,
            ) {
                self.shelf = Some(library::Shelf::load());
                ui.ctx().request_discard("Open saved setups");
            }
        }
        self.controls(ui, left);
    }

    fn setup(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 13.), "Three-way study", 21., TEXT);
        if self.job.is_none()
            && self.result.is_none()
            && button(ui, rect(r.right() - 103., y, 103., 30.), "Edit setup", None)
        {
            self.editor = Some(editor::Editor::new(&self.draft));
            ui.ctx().request_discard("Edit three-way settings");
        }
        if self.result.is_some() {
            let toggle = rect(r.right() - 103., y, 103., 30.);
            if self.before.is_some() {
                let title = if self.compare { "Summary" } else { "Compare" };
                if button(ui, toggle, title, Some(BLUE)) {
                    self.compare = !self.compare;
                    let focus = if self.compare { "Summary" } else { "Compare" };
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                    ui.ctx().request_discard("Compare two solves");
                }
            } else {
                self.challenge.toggle(ui, toggle);
            }
        }
        let w = (r.width() - 18.) / 4.;
        for (i, name) in ["Flop", "Turn", "River", "All hands"]
            .into_iter()
            .enumerate()
        {
            let b = rect(x + i as f32 * (w + 6.), y + 42., w, 34.);
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                let pick = button_response(ui, b, name, (Some(i) == self.example).then_some(BLUE));
                pick.widget_info(|| {
                    WidgetInfo::selected(
                        Role::RadioButton,
                        pick.enabled(),
                        Some(i) == self.example,
                        format!("{name} example"),
                    )
                });
                if pick.clicked() && self.example != Some(i) {
                    self.example = Some(i);
                    self.draft = example(i);
                    self.overview = overview::Ranges::new(&self.draft);
                    self.challenge = Default::default();
                    self.error = None;
                    self.result = None;
                    self.before = None;
                    self.compare = false;
                    ui.ctx().request_discard("Change the example");
                }
            });
        }
        let field = rect(x, y + 91., r.width(), (r.height() * 0.27).clamp(124., 191.));
        let study = &self.draft;
        ui.painter().rect_filled(field, 14, rgb(19, 63, 61));
        outline(ui, field, 14, rgb(44, 103, 96));
        let pot = format!("Pot   {} bb", study.pot_bb);
        ui.painter().text(
            field.center_top() + vec2(0., 23.),
            Align2::CENTER_CENTER,
            &pot,
            bold(17.),
            TEXT,
        );
        let board = parse_board(&study.board).unwrap();
        let cw = ((r.width() - 56.) / 5.).min((field.height() - 58.) * 0.73);
        let top = field.center().y + 15. - cw / 1.46;
        for (i, c) in board.iter().enumerate() {
            let left = field.center().x - (cw + 7.) * (board.len() as f32 * 0.5 - i as f32) + 3.5;
            card(ui, rect(left, top, cw, cw / 0.73), *c);
        }
        readout(ui, field, "community", || {
            format!("{pot}. Board {}", card_names(&board))
        });
        let players = r
            .with_min_y(field.bottom() + 14.)
            .with_max_y(r.bottom() - 64.);
        let height = players.height() / 3.;
        for i in 0..3 {
            let row = rect(x, players.top() + i as f32 * height, r.width(), height);
            let seat = if i + 1 == study.button {
                format!("Seat {}   ·   Button", i + 1)
            } else {
                format!("Seat {}", i + 1)
            };
            let stack = format!("{} bb", study.stacks_bb[i]);
            let y = row.center().y;
            heading(ui, pos2(x, y - 11.), &seat, 15., TEXT);
            right(ui, pos2(r.right(), y - 11.), &stack, 15., TEXT);
            if self
                .overview
                .line(ui, row, i, self.result.is_none() && self.job.is_none())
            {
                self.editor = Some(editor::Editor::range(study, i));
                ui.ctx().request_discard("Read the full seat range");
            }
            if i > 0 {
                ui.painter()
                    .hline(row.x_range(), row.top(), Stroke::new(1., LINE));
            }
            readout(ui, row, ("seat", i), || {
                format!("{seat}, {stack}. Range {}", self.overview.rows[i])
            });
        }
    }

    fn active_study(&self) -> Study {
        self.all_in
            .as_ref()
            .and_then(all_in::Pair::selected)
            .map_or(&self.draft, |(s, _)| s)
            .clone()
    }

    fn accept(&mut self, study: Study) {
        self.accuracy = None;
        self.sizing = None;
        let lesson = self.all_in.take();
        let previous = lesson
            .as_ref()
            .and_then(all_in::Pair::selected)
            .or_else(|| {
                self.result
                    .as_ref()
                    .map(|r| (&self.draft, r.solution.as_ref()))
            });
        self.before = previous.and_then(|(old, solution)| {
            impact::Before::capture(old, &study, solution, self.walk.as_ref()?)
        });
        self.compare = false;
        self.walk = None;
        self.result = None;
        self.draft = study;
        self.overview = overview::Ranges::new(&self.draft);
        self.example = None;
        self.challenge = Default::default();
        self.error = None;
    }

    fn solve(&mut self, ui: &Ui) {
        self.error = None;
        let query = self.before.as_ref().and_then(impact::Before::query);
        match job::solve(ui.ctx().clone(), self.draft.clone(), query) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
    }

    fn controls(&mut self, ui: &Ui, r: Rect) {
        let run = r.with_min_y(r.bottom() - 43.);
        if let Some(job) = &self.job {
            if button(
                ui,
                run,
                if job.stopping() {
                    "Stopping…"
                } else {
                    "Stop study"
                },
                None,
            ) {
                job.stop();
                ui.ctx().request_discard("Stop study");
            }
        } else if let Some(report) = &self.result {
            let mut back = run;
            if self.example == Some(3) {
                let experiment = run.with_min_x(run.center().x + 5.);
                back.max.x = run.center().x - 5.;
                if button(ui, experiment, "Try a lock", Some(GOLD)) {
                    self.walk = Some(walk::Walk::fold_lesson(
                        ui,
                        &report.solution,
                        self.draft.memory_mib,
                    ));
                    ui.ctx()
                        .request_discard("See how a forced fold changes the river");
                }
            }
            if button(ui, back, "Back to setup", None) {
                self.result = None;
                self.compare = false;
                self.challenge = Default::default();
                ui.ctx().request_discard("Back to setup");
            }
        } else if button(ui, run, "Solve study", Some(MINT)) {
            self.solve(ui);
            ui.ctx().request_discard("Start three-way study");
        }
    }
}
