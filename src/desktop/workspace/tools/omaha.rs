mod compare;
pub(super) mod lesson;
mod method;
mod preflop;
mod preview;
mod progress;
mod report;
mod solve;
mod streets;

use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use report::Report;
use solve::{Draft, Example, Game};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

struct Job<T> {
    rx: Receiver<Result<T, String>>,
    cancel: Arc<AtomicBool>,
}

impl<T: Send + 'static> Job<T> {
    fn spawn(
        ctx: Context,
        work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::Builder::new()
            .name("omaha".into())
            .spawn(move || {
                let _ = tx.send(work(&flag));
                ctx.request_repaint();
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { rx, cancel })
    }

    fn poll(&self) -> Option<Result<T, String>> {
        match self.rx.try_recv() {
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("The Omaha worker stopped unexpectedly.".into()))
            }
            Ok(result) => Some(result),
        }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Default)]
pub(super) struct Omaha {
    pub(super) lesson: lesson::Lesson,
    pub(super) preflop: preflop::Lesson,
    draft: Draft,
    screen: Screen,
    job: Option<Job<Answer>>,
    comparison: compare::Comparison,
    run: progress::Run,
    settings: bool,
    preview: Option<Result<preview::Preview, String>>,
    streets: streets::Panel,
}

enum Answer {
    Game(Box<Game>),
    Scores,
}

#[derive(Default)]
enum Screen {
    #[default]
    Example,
    Edited,
    Running,
    Comparing,
    Compared,
    Error(String),
    Solved(Box<Report>),
}

impl Draft {
    fn edit(&mut self, ui: &mut Ui, r: Rect) -> Option<Screen> {
        let x = r.left();
        let half = (r.width() - 10.) / 2.;
        let col = x + half + 10.;
        let extra = (r.height() - 524.).clamp(0., 160.) / 10.;
        let w = (r.width() - 12.) / 3.;
        for (i, (title, example)) in [
            ("Pot bluff", Example::Bluff),
            ("Capped bets", Example::Capped),
            ("All hands", Example::Full),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                rect(x + i as f32 * (w + 6.), r.top(), w, 32.),
                title,
                (self.example == Some(example)).then_some(BLUE),
            ) {
                *self = Self::example(example);
                ui.ctx().request_discard("Load Omaha river example");
                return Some(Screen::Example);
            }
        }
        let mut changed = false;
        let mut error = None;
        let mut field = |area: Rect, name: &str, text: &mut String, multi: bool| {
            label(ui, area.min - vec2(0., 12.), name, 13., MUTED);
            changed |= fields::input(ui, area, name, text, multi);
            let spoken = name.split("  ·").next().unwrap_or(name);
            ui.ctx()
                .accesskit_node_builder(ui.make_persistent_id(name), |node| node.set_label(spoken));
            let max = if multi { fields::INLINE_BYTES } else { 48 };
            if text.len() > max {
                *text = String::new();
                error = Some(Screen::Error(format!(
                    "{name} cleared. Use up to {max} bytes."
                )));
                ui.ctx().request_discard("Reject oversized Omaha input");
            }
        };
        let mut y = r.top() + 55.;
        field(
            rect(x, y, r.width(), 30.),
            "River board  ·  5 cards",
            &mut self.board,
            false,
        );
        y += 53. + extra;
        for (i, name) in [
            "OOP hands  ·  out of position, acts first",
            "IP hands  ·  in position, acts second",
        ]
        .iter()
        .enumerate()
        {
            field(
                rect(x, y, r.width(), 48. + extra),
                name,
                &mut self.ranges[i],
                true,
            );
            y += 71. + 2. * extra;
        }
        for ((a, left), (b, right)) in [
            (
                ("Start pot (chips)", &mut self.pot),
                ("Eff. stack (chips)", &mut self.stack),
            ),
            (
                ("Bets (% pot)", &mut self.bets),
                ("Threads", &mut self.threads),
            ),
            (
                ("Gap target (% pot)", &mut self.target),
                ("Max rounds", &mut self.rounds),
            ),
        ] {
            field(rect(x, y, half, 30.), a, left, false);
            field(rect(col, y, half, 30.), b, right, false);
            y += 53. + extra;
        }
        label(ui, pos2(x, y - 12.), "Who can bet?", 13., MUTED);
        for (at, title, ip) in [(x, "IP only", true), (col, "Either seat", false)] {
            let active = self.ip_only == ip;
            if button(ui, rect(at, y, half, 32.), title, active.then_some(BLUE)) && !active {
                self.ip_only = ip;
                changed = true;
                ui.ctx().request_discard("Change opening bets");
            }
        }
        if changed {
            // Work settings change the solve, but the lesson still describes this spot.
            self.example = self.example.filter(|&id| {
                let original = Self::example(id);
                self.board == original.board
                    && self.ranges == original.ranges
                    && self.pot == original.pot
                    && self.stack == original.stack
                    && self.bets == original.bets
                    && self.ip_only == original.ip_only
            });
            ui.ctx().request_discard("Clear Omaha strategy");
            return Some(error.unwrap_or(Screen::Edited));
        }
        error
    }
}

impl Omaha {
    pub(super) fn size_notice(&self) -> Option<&'static str> {
        self.streets.size_notice()
    }

    pub(super) fn menu_notice(&self) -> Option<&'static str> {
        self.streets.menu_notice()
    }

    pub(super) fn open_locks(&mut self) {
        self.streets.open_locks();
    }

    pub(super) fn open_menu(&mut self) {
        self.streets.bet_menu();
    }

    pub(super) fn group_notice(&self) -> Option<&'static str> {
        self.streets.group_notice()
    }

    pub(super) fn open_groups(&mut self) {
        self.streets.groups();
    }

    pub(super) fn open_sizes(&mut self) {
        self.streets.compare_sizes();
    }

    pub(super) fn open_setups(&mut self) {
        self.streets.browse();
    }

    fn start(&mut self, ctx: Context, compare: bool) {
        self.settings = false;
        let draft = self.draft.clone();
        self.run = progress::Run::default();
        let meter = self.run.meter.clone();
        self.comparison = compare::Comparison::default();
        let table = self.comparison.clone();
        match Job::spawn(ctx, move |cancel| {
            if compare {
                table.run(&draft, cancel)?;
                Ok(Answer::Scores)
            } else {
                draft
                    .solve(cancel, |p| meter.lock().unwrap().record(p))
                    .map(|game| Answer::Game(Box::new(game)))
            }
        }) {
            Ok(job) => {
                self.job = Some(job);
                self.screen = if compare {
                    Screen::Comparing
                } else {
                    Screen::Running
                };
            }
            Err(e) => self.screen = Screen::Error(e.to_string()),
        }
    }

    fn poll(&mut self) {
        let Some(result) = self.job.as_ref().and_then(Job::poll) else {
            return;
        };
        self.job = None;
        // An edit or a new example supersedes the answer, but the
        // previous job keeps the worker slot until it finishes.
        if matches!(self.screen, Screen::Running | Screen::Comparing) {
            self.screen = match result {
                Ok(Answer::Game(game)) => Screen::Solved(Box::new(Report::new(*game))),
                Ok(Answer::Scores) => Screen::Compared,
                Err(e) => Screen::Error(e),
            };
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, explore: bool) {
        self.poll();
        if explore {
            return self.streets.show(ui, body, gap);
        }
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("omaha river").max_rect(body));
        let form = body.with_max_x(body.left() + (body.width() * 0.296).clamp(296., 366.));
        panel(ui, form);
        let inner = form.shrink(14.);
        if let Some(state) = self.draft.edit(ui, inner) {
            self.preview = None;
            if let Some(job) = &self.job {
                job.cancel.store(true, Ordering::Relaxed);
            }
            if matches!(state, Screen::Example) {
                self.settings = false;
            }
            self.screen = state;
        }
        let bar = rect(
            inner.left(),
            inner.bottom() - 78.,
            inner.width() - 118.,
            29.,
        );
        if self.job.is_none() {
            if button(
                ui,
                bar,
                &self.draft.method_title(),
                self.settings.then_some(BLUE),
            ) {
                self.settings = !self.settings;
                ui.ctx().request_discard("Toggle river settings");
            }
        } else {
            label(ui, bar.left_center(), self.draft.method_title(), 13., MUTED);
        }
        right(
            ui,
            bar.right_center() + vec2(118., 0.),
            "No raises or rake",
            13.,
            MUTED,
        );
        let run = inner.with_min_y(inner.bottom() - 42.);
        let issue = if matches!(self.screen, Screen::Edited | Screen::Error(_)) {
            match self
                .preview
                .get_or_insert_with(|| preview::Preview::new(&self.draft))
            {
                Ok(p) if p.over_budget() => Some("Reduce rounds to solve"),
                Err(_) => Some("Check setup to solve"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(job) = &self.job {
            if matches!(self.screen, Screen::Running | Screen::Comparing) {
                if button(ui, run, "Cancel solve", Some(CORAL)) {
                    job.cancel.store(true, Ordering::Relaxed);
                    self.screen = Screen::Edited;
                    ui.ctx().request_discard("Stop Omaha solve");
                }
            } else {
                ui.painter().text(
                    run.center(),
                    Align2::CENTER_CENTER,
                    "Stopping…",
                    bold(15.),
                    MUTED,
                );
            }
        } else if let Some(hint) = issue {
            ui.painter()
                .text(run.center(), Align2::CENTER_CENTER, hint, bold(14.), GOLD);
        } else if matches!(self.screen, Screen::Example)
            || button(ui, run, "Solve river", Some(MINT))
        {
            self.start(ui.ctx().clone(), false);
            ui.ctx().request_discard("Start Omaha solve");
        }

        let desk = body.with_min_x(form.right() + gap);
        if self.settings {
            if self.draft.options(ui, desk, &mut self.settings) {
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Update river method");
            }
            if issue.is_none() && method::compare_button(ui, desk) {
                self.start(ui.ctx().clone(), true);
                ui.ctx().request_discard("Start method comparison");
            } else if !self.settings {
                ui.ctx().request_discard("Close river settings");
            }
            return;
        }
        if matches!(self.screen, Screen::Edited)
            && let Some(Ok(preview)) = &self.preview
        {
            if preview.show(ui, desk, &self.draft) {
                self.draft.rounds = preview.allowed().to_string();
                self.preview = None;
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Fit Omaha budget");
            }
            return;
        }
        let (title, description, color) = match &mut self.screen {
            Screen::Solved(report) => return report.show(ui, desk, gap),
            Screen::Comparing | Screen::Compared => {
                let running = self.job.is_some();
                if let Some(i) = self.comparison.show(ui, desk, &self.draft, running) {
                    self.draft.schedule = method::RULES[i].0;
                    self.start(ui.ctx().clone(), false);
                    ui.ctx().request_discard("Solve compared river method");
                }
                return;
            }
            Screen::Edited => (
                "Check your setup",
                self.preview
                    .as_ref()
                    .and_then(|x| x.as_ref().err())
                    .map_or("Check each field.", String::as_str),
                CORAL,
            ),
            Screen::Error(e) => ("Check your setup", e.as_str(), CORAL),
            Screen::Running | Screen::Example => return self.run.show(ui, desk, &self.draft),
        };
        panel(ui, desk);
        let r = desk.shrink(26.);
        heading(ui, r.min + vec2(0., 14.), title, 20., color);
        paragraph(
            ui,
            r.with_min_y(r.top() + 46.).with_max_y(r.top() + 144.),
            description,
            TEXT,
        );
        for (i,(name,hint)) in [
            ("Four cards per hand","Use * for every hand, AcAd* for hands containing both aces, or a list like QhQdJh3s:0.5,AsKsQcJc. The first hand has half weight."),
            ("Opening bets","Enter up to three percentages, such as 33,75,100. Bets cannot exceed the pot or the effective stack. With IP only, OOP checks first."),
            ("Work budget","All hands covers 178,365 holdings per seat. Start with 128 rounds. Fewer bet sizes leave more time for refining each decision."),
        ].into_iter().enumerate(){
            let y=r.top()+160.+i as f32*105.;
            heading(ui,pos2(r.left(),y),name,16.,MINT);
            paragraph(ui,r.with_min_y(y+18.).with_max_y(y+90.),hint,MUTED);
        }
    }
}
