mod deal;
mod draft;
mod editor;
mod fields;
mod jobs;
mod library;
mod limits;
mod live;
mod model;
mod paint;
mod personal;
mod range;
mod revisit;
mod running;
mod saved;
mod sizing;
mod solutions;
mod store;
mod study;
#[cfg(target_os = "macos")]
mod wide;
mod workspace;

use editor::Editor;
use eframe::egui::*;
use model::Setup;
use paint::*;
use range::Seat;
use std::{sync::mpsc::TryRecvError, thread, time::Duration};
use study::{Focus, Session};
use workspace::Workspace;

pub fn launch() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("gg.wsolver.desktop")
            .with_inner_size([1280., 820.])
            .with_min_inner_size([1024., 680.]),
        ..Default::default()
    };
    eframe::run_native(
        "WSolver",
        options,
        Box::new(|cc| Ok(Box::new(Desk::new(&cc.egui_ctx)))),
    )
}

enum State {
    Editing,
    Running {
        focus: Option<Focus>,
        input: Box<Setup>,
        job: running::Job,
    },
    Failed(model::Failure),
    Ready(Box<Session>),
}

pub struct Desk {
    workspace: Workspace,
    example: Setup,
    setup: Setup,
    editor: Option<Editor>,
    sizing: Option<sizing::Editor>,
    limits: limits::Panel,
    // Only a deal pushes a session. A flop can have at most two successors.
    parents: Vec<(Setup, Box<Session>)>,
    report: Option<thread::JoinHandle<()>>,
    live: Option<live::Analysis>,
    #[cfg(target_os = "macos")]
    progress: Option<live::progress::Panel>,
    retiring: Option<thread::JoinHandle<()>>,
    state: State,
}

impl Desk {
    pub fn new(ctx: &Context) -> Self {
        theme(ctx);
        let example = Setup::default();
        let mut desk = Self {
            workspace: Workspace::default(),
            setup: example.clone(),
            example,
            editor: None,
            sizing: None,
            limits: limits::Panel::default(),
            parents: Vec::new(),
            report: None,
            live: None,
            #[cfg(target_os = "macos")]
            progress: None,
            retiring: None,
            state: State::Editing,
        };
        desk.start(ctx, None);
        desk
    }

    fn start(&mut self, ctx: &Context, focus: Option<Focus>) {
        self.parents.clear();
        self.solve(ctx, focus);
    }

    // Estimates, card reports and a retiring live trainer can still own worker pools.
    fn drain(&mut self) -> impl FnOnce() + Send + use<> {
        let estimate = self.limits.take_job();
        let report = self.report.take();
        let live = self.retiring.take();
        move || {
            if let Some(job) = estimate {
                let _ = job.recv();
            }
            for job in [report, live].into_iter().flatten() {
                let _ = job.join();
            }
        }
    }

    fn solve(&mut self, ctx: &Context, focus: Option<Focus>) {
        self.launch_solve(ctx, focus, running::Run::Regular);
    }

    fn launch_solve(&mut self, ctx: &Context, focus: Option<Focus>, run: running::Run) {
        self.release_live();
        if let Err(message) = self.setup.check_size() {
            self.state = State::Failed(message.into());
            return;
        }
        let input = Box::new(self.setup.clone());
        self.state = State::Running {
            focus,
            job: running::Job::start(ctx.clone(), (*input).clone(), run, self.drain()),
            input,
        };
    }

    fn poll(&mut self, ctx: &Context) {
        if let Some(job) = &self.retiring {
            if job.is_finished() {
                self.retiring = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        if let Some(job) = &self.report {
            if job.is_finished() {
                self.report = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let State::Running { job, input, focus } = &self.state else {
            return;
        };
        if **input != self.setup && input.limits.compact.is_some() {
            job.cancel();
        }
        let result = match job.rx.try_recv() {
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => {
                Err("The solver stopped unexpectedly. Try a smaller range."
                    .to_string()
                    .into())
            }
            Ok(result) => result,
        };
        self.state = if job.cancelled() || **input != self.setup {
            State::Editing
        } else {
            match result.and_then(|study| {
                Session::from_solve(study, *focus, &input.line).map_err(model::Failure::from)
            }) {
                Ok(session) => State::Ready(Box::new(session)),
                Err(error) => State::Failed(error),
            }
        };
    }

    fn draining(&self, ui: &Ui) -> bool {
        self.report.is_some()
            || self.retiring.is_some()
            || ui.data(|data| {
                data.get_temp::<std::sync::Weak<()>>(Id::unique("What if worker"))
                    .is_some_and(|job| job.strong_count() > 0)
            })
    }

    fn controls(&mut self, ui: &mut Ui, body: Rect, focused: bool) {
        let x = body.left();
        let top = body.top();
        let w = body.width();

        let busy = matches!(self.state, State::Running { .. });
        if let Some((_, previous)) = self.parents.last() {
            let title = if previous.study.board.len() == 3 {
                "Back to flop"
            } else {
                "Back to turn"
            };
            let back = if focused {
                rect(x + 271., body.bottom() - 27., 114., 29.)
            } else {
                rect(body.right() - 114., top - 2., 114., 30.)
            };
            if busy {
                right(ui, back.right_center(), "Solving…", 14., MUTED);
            } else if button(ui, back, title, None) {
                let (setup, session) = self.parents.pop().unwrap();
                self.setup = setup;
                self.state = State::Ready(session);
                ui.ctx().request_discard("Restored previous street");
                return;
            }
        } else if !focused
            && !busy
            && self.setup != self.example
            && button(
                ui,
                rect(body.right() - 98., top - 2., 98., 30.),
                "Example",
                None,
            )
        {
            self.setup.clone_from(&self.example);
            self.start(ui.ctx(), None);
        }
        let busy = matches!(self.state, State::Running { .. });
        let prior = self.editor.as_ref().map(|_| self.setup.clone());
        if self
            .editor
            .as_mut()
            .is_some_and(|e| e.show(ui.ctx(), &mut self.setup))
        {
            self.editor = None;
        }
        let applied = sizing::show(ui.ctx(), &mut self.sizing, &mut self.setup);
        // A dismissed What if? or Check method can still be finishing a pass.
        let draining = self.draining(ui);
        let blocked = if self.live.is_some() {
            Some("Use Refine live to continue or end training. Applying changes releases it.")
        } else if busy || draining {
            Some("Wait for the current job to finish.")
        } else {
            None
        };
        let limits_changed = match self.limits.show(ui.ctx(), &mut self.setup, blocked) {
            limits::Change::None => false,
            limits::Change::Applied => true,
            limits::Change::Solve(run) => {
                self.launch_solve(ui.ctx(), None, run);
                return;
            }
            #[cfg(target_os = "macos")]
            limits::Change::Saved => {
                self.progress = Some(live::progress::Panel::open(false, busy || draining));
                ui.ctx().request_discard("Review saved progress");
                return;
            }
            limits::Change::Live => {
                self.start_live(ui.ctx());
                return;
            }
        };
        if focused {
            let action = rect(x, top + 31., 108., 28.);
            if limits_changed {
                self.state = State::Editing;
                self.release_live();
                ui.ctx().request_discard("Show edited settings");
            } else if let Some(live) = &mut self.live {
                refine(ui, action, live, &self.setup, draining);
            } else if button(ui, action, "Solve settings", None) {
                self.limits.open(self.setup.limits);
            }
            return;
        }
        let range_summary = if !self.parents.is_empty() {
            Some("Reached range")
        } else if matches!(&self.state, State::Ready(s) if s.study.reopened) {
            Some("Saved range")
        } else {
            None
        };
        let (inputs_changed, options_changed) = form(
            ui,
            body,
            &mut self.setup,
            &mut self.editor,
            &mut self.sizing,
            range_summary,
        );
        let inputs_changed = inputs_changed || prior.is_some_and(|before| before != self.setup);
        if inputs_changed {
            self.parents.clear();
        }
        let edited = inputs_changed || options_changed || applied;
        if edited {
            self.limits.dismiss();
            self.setup.line.clear();
            if let Ok(board) = self.setup.cards()
                && let Some(menus) = &mut self.setup.menus
            {
                menus.set_start(board.len() - 3);
            }
        }
        if edited || limits_changed {
            if let State::Running { job, input, .. } = &self.state {
                if input.limits.compact.is_some() {
                    job.cancel();
                }
            } else {
                self.state = State::Editing;
                self.release_live();
            }
        }
        let settings = rect(x, body.bottom() - 42., (w - 8.) / 2., 42.);
        let solve = settings.translate(vec2(settings.width() + 8., 0.));
        if button(ui, settings, "Solve settings", None) {
            self.limits.open(self.setup.limits);
        }
        let limits = self.setup.limits;
        let missed =
            matches!(&self.state, State::Ready(s) if s.study.stopped != wsolver::Stop::Target);
        let summary = if let Some(compact) = limits.compact {
            let schedule = model::schedule_name(compact.schedule());
            if self.live.is_some() {
                Some(if missed {
                    (format!("Live · {schedule} · Provisional"), GOLD)
                } else {
                    (format!("Live · {schedule} · In memory"), MINT)
                })
            } else if let State::Running { job, .. } = &self.state
                && let Some(mib) = job.wide_mib
            {
                Some((format!("Wide · Stock · {mib} MiB this run"), MINT))
            } else if matches!(&self.state, State::Ready(s) if s.study.wide) {
                let result = if missed { "Provisional" } else { "Target met" };
                Some((
                    format!("Wide · Session only · {result}"),
                    if missed { GOLD } else { MINT },
                ))
            } else if matches!(&self.state, State::Ready(s) if s.study.guarded) {
                let result = if missed { "Provisional" } else { "Target met" };
                Some((
                    format!("Guarded · {schedule} · {result}"),
                    if missed { GOLD } else { MINT },
                ))
            } else if missed {
                Some((format!("Compact · {schedule} · Provisional"), GOLD))
            } else {
                Some((
                    format!("Compact · {schedule} · {} MiB limit", limits.max_memory_mb),
                    MINT,
                ))
            }
        } else if missed {
            Some(("Provisional strategy".to_owned(), GOLD))
        } else if !limits.is_default() {
            Some((
                format!(
                    "Custom · {} iter · {} s · {} MiB",
                    limits.max_iterations, limits.max_seconds, limits.max_memory_mb
                ),
                MUTED,
            ))
        } else {
            None
        };
        if let Some((text, color)) = summary {
            ui.painter().text(
                pos2(body.center().x, solve.top() - 10.),
                Align2::CENTER_CENTER,
                text,
                bold(12.),
                color,
            );
        }
        // A budget refusal leaves the decision reachable after changing limits.
        let restart =
            matches!(&self.state, State::Failed(e) if e.message == model::LINE_UNAVAILABLE);
        if busy {
            ui.painter().text(
                solve.center(),
                Align2::CENTER_CENTER,
                "Solving…",
                bold(15.),
                MINT,
            );
        } else if let Some(live) = &mut self.live {
            refine(ui, solve, live, &self.setup, draining);
        } else if button(
            ui,
            solve,
            if restart {
                "Solve from start"
            } else {
                "Solve spot"
            },
            (!matches!(self.state, State::Ready(_))).then_some(MINT),
        ) {
            if restart {
                self.setup.line.clear();
            }
            self.solve(ui.ctx(), None);
        }
    }

    fn spot_view(&mut self, ui: &mut Ui, content: Rect, gap: f32) {
        let width = ((content.width() + gap * 2.) * 0.238).clamp(266., 326.);
        let left = content.with_max_x(content.left() + width);
        let session = match &mut self.state {
            State::Ready(session) if session.practicing() => {
                // Keep the setup out of the widget and accessibility trees for a blind deal.
                session.show(ui, content, gap, false, &mut self.workspace.personal);
                return;
            }
            State::Ready(session) => {
                // Pin the editor if a resize would hide it under an open draft.
                if (self.editor.is_some() || self.sizing.is_some()) && session.focused(ui) {
                    session.setup_open = Some(true);
                }
                Some(session)
            }
            _ => None,
        };
        let focused = session.as_ref().is_some_and(|s| s.focused(ui));
        let (main, body) = if focused {
            let (grid, _) = study::space::panes(content, gap, true);
            panel(ui, grid);
            (content, study::space::inner(grid, gap, true))
        } else {
            panel(ui, left);
            (content.with_min_x(left.right() + gap), left.shrink(18.))
        };
        if let Some(session) = session {
            if session.disclosure(ui, body) {
                return;
            }
        } else {
            heading(ui, body.left_top() + vec2(0., 13.), "Spot setup", 20., TEXT);
        }
        self.controls(ui, body, focused);
        let (title, body, color) = match &mut self.state {
            State::Ready(session) => {
                session.show(
                    ui,
                    main,
                    gap,
                    self.report.is_some(),
                    &mut self.workspace.personal,
                );
                if self.setup.line != session.line() {
                    self.setup.line = session.line().to_vec();
                }
                if let Some((child, focus)) =
                    session.deal(ui.ctx(), &self.setup, &mut self.report, &mut self.limits)
                {
                    let State::Ready(parent) = std::mem::replace(&mut self.state, State::Editing)
                    else {
                        unreachable!()
                    };
                    self.parents
                        .push((std::mem::replace(&mut self.setup, child), parent));
                    self.solve(ui.ctx(), focus);
                    ui.ctx().request_discard("Started next street");
                }
                return;
            }
            State::Failed(e) => ("Check your spot", e.message.clone(), CORAL),
            State::Editing => match draft::show(ui, main, &self.setup) {
                Ok(check) => {
                    if check {
                        self.limits.check_memory(self.setup.limits);
                        ui.ctx().request_discard("Open the memory estimate");
                    }
                    return;
                }
                Err(e) => ("Check your spot", e, CORAL),
            },
            State::Running { job, input, .. } => {
                if let Some(method) = input.limits.compact {
                    job.show(ui, main, input, method);
                    return;
                }
                let message = if **input != self.setup {
                    "Settings changed. This result will be discarded. Solve again when the current job finishes.".into()
                } else {
                    format!(
                        "The solver checks its {}-second limit after each iteration. Setup and reporting can add time.",
                        input.limits.max_seconds
                    )
                };
                (
                    "Solving locally",
                    format!(
                        "{:.1} s elapsed   ·   {message}",
                        job.started.elapsed().as_secs_f32()
                    ),
                    MINT,
                )
            }
        };
        panel(ui, main);
        let p = main.center() - vec2(210., 74.);
        heading(ui, p, title, 25., color);
        paragraph(ui, rect(p.x, p.y + 34., 430., 130.), &body, MUTED);
        if matches!(self.state, State::Failed(_))
            && (body.starts_with(model::COMPACT_MEMORY)
                || (body.starts_with("tree exceeds the ")
                    && body.contains("MiB budget or node limit")))
        {
            let retry = match &self.state {
                State::Failed(problem) if self.live.is_none() && !self.draining(ui) => {
                    problem.retry_mib
                }
                _ => None,
            };
            let tip = if retry.is_some() {
                "You can run this spot as entered. This updates the memory limit in Solve settings. Leave room for the app and macOS."
            } else {
                "Check how much memory this game needs. If it fits within 8 GiB, you can raise the limit without changing the cards or bets."
            };
            paragraph(ui, rect(p.x, p.y + 94., 430., 70.), tip, TEXT);
            readout(ui, rect(p.x, p.y, 430., 164.), "memory review", || {
                format!("{title}. {body} {tip}")
            });
            let open = rect(p.x, p.y + 168., 204., 40.);
            if button(ui, open, "Open solve settings", None) {
                self.limits.open(self.setup.limits);
            }
            if button(
                ui,
                open.translate(vec2(216., 0.)),
                "Check memory",
                retry.is_none().then_some(MINT),
            ) {
                self.limits.check_memory(self.setup.limits);
                ui.ctx()
                    .request_discard("Check this spot's memory requirement");
            }
            if let Some(mib) = retry
                && button(
                    ui,
                    rect(p.x, p.y + 220., 420., 44.),
                    &format!("Use {mib} MiB & solve"),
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
                self.setup.limits.max_memory_mb = mib;
                self.solve(ui.ctx(), None);
                ui.ctx()
                    .request_discard("Solve within the approved memory limit");
            }
            return;
        }
        let tip = if !self.parents.is_empty() && matches!(self.state, State::Failed(_)) {
            "Adjust bet sizes or solve settings here, or go back to the previous street to try a different card. Your earlier solution is still available."
        } else if matches!(self.state, State::Failed(_)) && self.setup.limits.compact.is_some() {
            "If the spot exceeds your budget, try Share equivalent in Solve settings, raise the memory limit or use fewer bet sizes."
        } else if matches!(self.state, State::Failed(_)) && !self.setup.limits.is_default() {
            "If the tree exceeds your budget, try reduced tables in Solve settings or fewer bet sizes. Estimate again before solving."
        } else {
            "Use 3 to 5 cards, for example Qs 9h 4d. Suits are s, h, d and c. For ranges, try 22+, AJs+, KQo, 76s:0.5."
        };
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 170.), vec2(430., 70.)),
            tip,
            MUTED,
        );
    }
}

fn refine(ui: &Ui, area: Rect, live: &mut live::Analysis, setup: &Setup, draining: bool) {
    if draining {
        right(ui, area.right_center(), "Finishing job…", 14., MUTED);
    } else if button(ui, area, "Refine live", Some(MINT)) {
        live.refine(setup);
        ui.ctx().request_discard("Review live limits");
    }
}

fn field(ui: &mut Ui, r: Rect, name: &str, value: &mut String, multi: bool) -> bool {
    if name != "Community cards" {
        label(ui, r.left_top() - vec2(0., 15.), name, 13., MUTED);
    }
    fields::input(ui, r, name, value, multi)
}

#[derive(Clone, Default)]
struct RangeCount {
    source: String,
    board: Option<Vec<chop_solver::cards::Card>>,
    counts: Option<(usize, Option<usize>)>,
}

fn range_count(
    ui: &Ui,
    name: &str,
    text: &str,
    board: Option<&[chop_solver::cards::Card]>,
) -> Option<(usize, Option<usize>)> {
    let id = ui.make_persistent_id(name);
    ui.data_mut(|data| {
        let cache = data.get_temp_mut_or_default::<RangeCount>(id);
        if cache.source != text || cache.board.as_deref() != board {
            text.clone_into(&mut cache.source);
            cache.board = board.map(<[_]>::to_vec);
            cache.counts = fields::Weights::counts(text, board).ok();
        }
        cache.counts
    })
}

fn range_button(
    ui: &Ui,
    area: Rect,
    name: &str,
    text: &str,
    board: Option<&[chop_solver::cards::Card]>,
    origin: Option<&str>,
) -> bool {
    let count = range_count(ui, name, text, board);
    let (title, detail, color) = match count {
        None => ("Invalid range".into(), "Check the format", CORAL),
        Some((0, _)) => ("Empty range".into(), "Use positive weights", GOLD),
        Some((n, Some(0))) => (format!("0 of {n}"), "All hands blocked", CORAL),
        Some((n, Some(live))) if live < n => (
            format!("{live} of {n}"),
            origin.unwrap_or("Available hands"),
            TEXT,
        ),
        Some((n, live)) => {
            let unit = if n == 1 { "combo" } else { "combos" };
            let state = if live.is_some() {
                origin.unwrap_or("All available")
            } else {
                "Check the board"
            };
            (format!("{n} {unit}"), state, TEXT)
        }
    };
    let explain = match count {
        Some((n, Some(live))) if n > 0 => format!(
            "{live} of {n} combos available on this board. {} blocked. Each hand with positive weight counts once.",
            n - live
        ),
        Some((n, None)) if n > 0 => {
            "This count includes all hands with positive weight. Fix the board to see how many remain.".into()
        }
        _ => format!("{title}. {detail}."),
    };
    let open = hit(ui, area, ("Edit weights", name));
    fields::Weights::restore_focus(ui, name, open.id);
    open.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            open.enabled(),
            format!("Edit weights for {name}"),
        )
    });
    ui.ctx().accesskit_node_builder(open.id, |node| {
        node.set_description(match origin {
            Some(source) => format!("{source}. {explain}"),
            None => explain.clone(),
        });
    });
    ui.painter().rect_filled(area, 7, WELL);
    let focused = open.has_focus();
    let hot = open.hovered() || focused;
    outline(ui, area, 7, if hot { MINT } else { LINE });
    heading(ui, area.left_center() + vec2(9., -9.), title, 14., color);
    label(ui, area.left_center() + vec2(9., 9.), detail, 12.5, MUTED);
    right(
        ui,
        area.right_center() - vec2(9., 0.),
        "Edit weights",
        13.,
        MINT,
    );
    // Wait for key-up so a held Enter or Space cannot type into the draft.
    let pending = open.id.with("activation");
    let armed = ui.data_mut(|data| data.remove_temp::<()>(pending).is_some());
    let clicked = open.clicked();
    let activate = if focused
        && (clicked || armed)
        && ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
    {
        ui.data_mut(|data| data.insert_temp(pending, ()));
        false
    } else {
        clicked
            || (armed
                && focused
                && ui.input(|i| i.key_released(Key::Enter) || i.key_released(Key::Space)))
    };
    open.on_hover_text(explain);
    activate
}

fn form(
    ui: &mut Ui,
    r: Rect,
    s: &mut Setup,
    editor: &mut Option<Editor>,
    sizing: &mut Option<sizing::Editor>,
    range_summary: Option<&str>,
) -> (bool, bool) {
    let x = r.left();
    let w = r.width();
    let half = (w - 12.) / 2.;
    let h = r.height();
    let compact = ((680. - h) / 110.).clamp(0., 1.);
    let dy = 39. - compact * 12.;
    let field_h = 36. - compact * 5.;
    let card_h = 66. - compact * 16.;
    let cw = ((w - 24.) / 5.).min(card_h * 0.78);
    let mut y = r.top() + 53. - compact * 8.;
    let strip = rect(x, y + 16., w, card_h);
    let open = hit(ui, strip, "board picker");
    if editor_link(ui, pos2(r.right(), y), "Pick cards", "board") || open.clicked() {
        *editor = Some(Editor::board(s));
    }
    let mut board = s.cards().ok();
    if let Some(cards) = &board {
        label(
            ui,
            pos2(x, y),
            ["Board  ·  Flop", "Board  ·  Turn", "Board  ·  River"][cards.len() - 3],
            13.,
            MUTED,
        );
        for i in 0..5 {
            let cr = rect(x + (w - cw) * i as f32 / 4., y + 16., cw, card_h);
            if let Some(c) = cards.get(i) {
                card(ui, cr, *c)
            } else {
                outline(ui, cr, 6, LINE);
            }
            if open.hovered() {
                outline(ui, cr.expand(2.), 8, MINT);
            }
        }
    } else {
        label(ui, pos2(x, y), "Board", 13., MUTED);
        paragraph(
            ui,
            rect(x, y + 17., w, card_h),
            "Enter 3 to 5 distinct cards using s, h, d or c.",
            CORAL,
        );
    }
    y += card_h + 28.;
    let mut changed = field(
        ui,
        rect(x, y, w, field_h),
        "Community cards",
        &mut s.board,
        false,
    );
    if changed {
        board = s.cards().ok();
    }
    y += field_h + dy;
    changed |= field(
        ui,
        rect(x, y, half, field_h),
        "Pot (bb) at start",
        &mut s.pot,
        false,
    );
    changed |= field(
        ui,
        rect(x + half + 12., y, half, field_h),
        "Effective stack (bb)",
        &mut s.stack,
        false,
    );
    y += field_h + dy;
    let range_h = (r.bottom() - y - 62. - 2. * field_h - 3. * dy) / 2.;
    for seat in [Seat::First, Seat::Second] {
        let area = rect(x, y, w, range_h);
        let text = seat.text(s);
        let name = seat.label();
        let id = ui.make_persistent_id(name);
        if (96..=fields::INLINE_BYTES).contains(&text.len()) && !ui.memory(|m| m.has_focus(id)) {
            label(ui, area.left_top() - vec2(0., 15.), name, 13., MUTED);
            if range_button(ui, area, name, text, board.as_deref(), range_summary) {
                *editor = Some(Editor::Weights(Box::new(fields::Weights::new(seat, s))));
            }
        } else {
            fields::Weights::restore_focus(ui, name, id);
            changed |= field(ui, area, name, text, true);
            if text.len() <= fields::INLINE_BYTES {
                ui.ctx()
                    .accesskit_node_builder(id, |node| node.set_label(name));
            }
        }
        if let Some(range) = fields::range_editor(ui, pos2(r.right(), y - 15.), seat, s) {
            *editor = Some(range);
        }
        y += range_h + dy;
    }
    let mut options = sizing::field(ui, rect(x, y, w, field_h), s, sizing);
    y += field_h + dy;
    options |= field(
        ui,
        rect(x, y, half, field_h),
        "Threads",
        &mut s.threads,
        false,
    );
    options |= field(
        ui,
        rect(x + half + 12., y, half, field_h),
        "Target gap (%)",
        &mut s.target,
        false,
    );
    (changed, options)
}
