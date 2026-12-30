mod equity;
mod find;
mod flops;
mod home;
mod review;
mod status;
mod tools;

use super::{Desk, Focus, Session, State, library, paint::*, saved::Shelf, solutions};
use eframe::egui::*;
use wsolver::Stop;

#[derive(Default, PartialEq, Clone, Copy, Hash, Debug)]
enum Page {
    #[default]
    Home,
    Study,
    Practice,
    Library,
    Equity,
    Review,
    Tools,
}

// Move the validated session between the active view and the window's single paused slot.
pub(super) struct SavedDrill {
    pub session: Session,
    pub slot: usize,
    pub revision: Option<u64>,
    pub name: String,
    pub decision: String,
    pub method: Option<&'static str>,
    pub focus: Option<Id>,
}

#[derive(Default)]
pub struct Workspace {
    paused: Option<Box<SavedDrill>>,
    page: Page,
    home: home::Home,
    pub(super) personal: super::personal::Panel,
    find: Option<find::Find>,
    find_key: Option<Key>,
    find_opener: Option<Id>,
    shelf: Shelf,
    cash: library::cash::Book,
    solutions: Option<solutions::View>,
    flops: Option<flops::Browser>,
    browsing: bool,
    equity: Option<equity::Calculator>,
    review: Option<review::Table>,
    tools: Option<tools::Tools>,
}

impl eframe::App for Desk {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.poll(ui.ctx());
        // Keep the entire source tab out of the blind view and accessibility tree.
        if self.workspace.personal.show(ui) || self.live_view(ui) {
            return;
        }
        if self.workspace.page == Page::Home
            && let Some(pin) = &mut self.workspace.home.pin
            && let Some(drill) = pin.poll(ui)
        {
            self.workspace.solutions = Some(drill);
            self.workspace.page = Page::Practice;
        }
        if let Some(view) = &mut self.workspace.solutions {
            if let Some((setup, study)) = view.poll(ui) {
                self.reopen(setup, Session::new(study, None));
            } else if self.workspace.page == Page::Library && view.practice_study().is_some() {
                // Only a successful, explicitly requested load replaces the paused set.
                self.workspace.paused = None;
                self.workspace.page = Page::Practice;
            } else if view.busy() {
                // Keep the current Study intact until the requested file validates.
                ui.disable();
            }
        }
        let screen = ui.max_rect();
        ui.painter().rect_filled(screen, 0, BG);
        let small = screen.width() < 1150. || screen.height() < 760.;
        let gap = if small { 12. } else { 18. };
        let top = if small { 60. } else { 68. };
        let bar = screen.with_max_y(screen.top() + top);
        let body = screen.shrink(gap).with_min_y(bar.bottom() + 6.);
        self.workspace.find_task(
            ui,
            &mut self.state,
            &self.setup,
            self.report.is_some()
                || self.retiring.is_some()
                || ui.data(|data| {
                    data.get_temp::<std::sync::Weak<()>>(Id::unique("What if worker"))
                        .is_some_and(|job| job.strong_count() > 0)
                }),
            self.live.is_some(),
            #[cfg(target_os = "macos")]
            &mut self.progress,
        );
        #[cfg(target_os = "macos")]
        if self.progress.is_some() {
            return;
        }
        if matches!(self.workspace.page, Page::Study | Page::Practice)
            && !ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            // Modal areas have their own accessibility roots.
            ui.ctx()
                .accesskit_node_builder(ui.unique_id(), |n| n.set_hidden());
        }
        let actions = self.workspace.header(ui, bar, &mut self.state);
        let busy = matches!(self.state, State::Running { .. });
        let mut open = None;
        let mut draft = None;
        match self.workspace.page {
            Page::Home => {
                let lesson = self.home(ui, body, gap);
                open = lesson.map(|l| (l.setup(), Some(Focus::Lesson(l))));
                draft = self.show_cash(ui, busy);
            }
            Page::Study | Page::Practice => {
                if let Some(view) = &mut self.workspace.solutions {
                    if view.show_drill(ui, body) {
                        self.workspace.visit(Page::Home, &mut self.state);
                        if self.workspace.paused.is_none() {
                            self.workspace.home.restore = Some("Start lesson");
                        }
                        ui.ctx().request_discard("Return to Home from saved drill");
                    }
                } else {
                    // The header precedes the editor in the tab order.
                    let before = std::mem::discriminant(&self.state);
                    self.spot_view(ui, body, gap);
                    if self.workspace.page == Page::Study
                        && matches!(&self.state, State::Ready(session) if session.practicing())
                    {
                        self.workspace.visit(Page::Practice, &mut self.state);
                        ui.ctx()
                            .request_discard("Practice the current Study decision");
                    }
                    if before != std::mem::discriminant(&self.state) {
                        ui.ctx().request_discard("Refresh solve status");
                    }
                }
            }
            Page::Tools => {
                draft = self.workspace.tools.get_or_insert_default().show(
                    ui,
                    body,
                    gap,
                    &self.setup,
                    busy || self.report.is_some() || self.retiring.is_some(),
                );
            }
            Page::Review => {
                let transfer = self
                    .workspace
                    .review
                    .get_or_insert_with(review::Table::new)
                    .show(ui, body, gap, actions, busy || self.report.is_some());
                match transfer {
                    Some(review::Transfer::Solve(setup, focus)) => {
                        open = Some((setup, Some(focus)))
                    }
                    Some(review::Transfer::Draft(setup)) => draft = Some(setup),
                    None => {}
                }
            }
            Page::Equity => {
                let copy = button(
                    ui,
                    actions.with_min_x(actions.right() - 124.),
                    "Use Study",
                    None,
                );
                let calculator = self
                    .workspace
                    .equity
                    .get_or_insert_with(|| equity::Calculator::new(&self.setup));
                if copy {
                    calculator.copy_study(&self.setup);
                }
                calculator.show(ui, body, gap);
            }
            Page::Library => {
                if let Some(view) = &mut self.workspace.solutions {
                    view.show(
                        ui,
                        body,
                        busy || self.report.is_some(),
                        &mut self.limits,
                        self.workspace.paused.as_deref(),
                    );
                } else if self.workspace.browsing {
                    open = self
                        .workspace
                        .flops
                        .get_or_insert_default()
                        .show(ui, body, gap, &self.setup, busy || self.report.is_some())
                        .map(|setup| (setup, None));
                } else {
                    open = library::show(
                        ui,
                        body,
                        &mut self.workspace.shelf,
                        &mut self.workspace.cash,
                        busy,
                    )
                    .map(|(setup, lesson)| (setup, lesson.map(Focus::Lesson)));
                    draft = self.show_cash(ui, busy);
                }
            }
        }
        if let Some(setup) = draft {
            self.release_live();
            self.parents.clear();
            self.setup = setup;
            self.state = State::Editing;
            self.workspace.page = Page::Study;
        } else if let Some((setup, focus)) = open {
            self.setup = setup;
            self.workspace.page = Page::Study;
            self.start(ui.ctx(), focus);
        }
        // Visiting the actual Study or playing it claims the launch example.
        // A Library drill owns a separate session and leaves that provenance alone.
        if matches!(self.workspace.page, Page::Study | Page::Practice)
            && self.workspace.solutions.is_none()
        {
            self.workspace.home.opened = true;
        }
        self.check_live_owner();
        let study = match &self.state {
            State::Ready(session) => Some(&session.study),
            _ => None,
        };
        self.workspace.shelf.dialog(ui.ctx(), &self.setup, study);
    }
}

impl Desk {
    fn show_cash(&mut self, ui: &Ui, busy: bool) -> Option<super::Setup> {
        let blocked = busy || self.report.is_some() || self.retiring.is_some();
        let (setup, study) = self.workspace.cash.show(ui, blocked, self.live.is_some())?;
        ui.ctx().request_discard("Show the cash study");
        if let Some(study) = study {
            self.reopen(setup, study);
            None
        } else {
            Some(setup)
        }
    }

    fn reopen(&mut self, setup: super::Setup, session: Session) {
        self.release_live();
        self.parents.clear();
        self.setup = setup;
        self.state = State::Ready(Box::new(session));
        self.workspace.solutions = None;
        self.workspace.page = Page::Study;
    }
}

fn playable(state: &State) -> bool {
    matches!(state, State::Ready(s) if !s.current().hands.is_empty())
}

impl Workspace {
    #[cfg(target_os = "macos")]
    pub(super) fn enter_live_study(&mut self, state: &mut State) {
        self.visit(Page::Study, state);
    }

    fn visit(&mut self, page: Page, state: &mut State) {
        if page == Page::Home {
            self.home.pin = None;
        }
        if let Some(drill) = self.solutions.as_mut().and_then(solutions::View::suspend) {
            self.paused = Some(drill);
        }
        self.page = page;
        self.cash.leave();
        self.solutions = None;
        if page == Page::Library {
            self.shelf.refresh();
        }
        if let State::Ready(s) = state
            && s.practicing() != (page == Page::Practice)
        {
            s.toggle();
        }
    }

    fn header(&mut self, ui: &Ui, r: Rect, state: &mut State) -> Rect {
        let p = ui.painter();
        let y = r.center().y;
        let mark = rect(r.left() + 11., y - 26., 154., 52.);
        let home = hit(ui, mark, Page::Home);
        let color = nav_tab(ui, &home, "Home", self.page == Page::Home);
        if home.clicked() {
            self.visit(Page::Home, state);
        }
        brand(ui, pos2(r.left() + 22., y - 18.));
        icon(p, pos2(r.left() + 69., y + 12.), Page::Home, color);
        heading(ui, pos2(r.left() + 80., y + 12.), "Home", 12., color);
        p.vline(r.left() + 174., y - 12. ..=y + 12., Stroke::new(1., LINE));
        p.hline(r.x_range(), r.bottom() - 3., Stroke::new(1., LINE));
        let drilling = self
            .solutions
            .as_ref()
            .and_then(|v| v.practice_study())
            .is_some();
        let playable = drilling || playable(state);
        if self.page == Page::Practice
            && !drilling
            && !matches!(state, State::Ready(s) if s.practicing())
        {
            self.page = Page::Study;
        }
        let pages = [
            (Page::Study, "Study"),
            (Page::Practice, "Practice"),
            (Page::Library, "Library"),
            (Page::Equity, "Equity"),
            (Page::Review, "Review"),
            (Page::Tools, "Tools"),
        ];
        let start = r.left() + 182.;
        let width = if r.width() >= 1280. { 138. } else { 80. };
        let find = rect(r.right() - 20. - width, y - 18., width, 36.);
        // Leave room for both Library buttons at minimum width.
        let step = remap_clamp(r.width(), 1024. ..=1280., 72. ..=102.);
        let end = find.left() - 10.;
        let start_actions = (start + step * pages.len() as f32 + 4.).max(end - 400.);
        let actions = Rect::from_x_y_ranges(start_actions..=end, find.y_range());
        for (i, (page, name)) in pages.into_iter().enumerate() {
            let tab = rect(start + i as f32 * step, y - 19., step - 4., 38.);
            let active = self.page == page;
            let enabled = page != Page::Practice || playable;
            let response = if enabled {
                hit(ui, tab, page)
            } else {
                ui.interact(tab, ui.make_persistent_id(page), Sense::hover())
                    .on_hover_text(
                        "Solve a spot and select a decision with live hands to practice.",
                    )
            };
            let color = nav_tab(ui, &response, name, active);
            if step >= 102. {
                let offset =
                    (tab.width() - p.layout_no_wrap(name.into(), bold(15.), color).size().x - 27.)
                        / 2.;
                icon(p, tab.left_center() + vec2(offset + 9., 0.), page, color);
                heading(
                    ui,
                    tab.left_center() + vec2(offset + 27., 0.),
                    name,
                    15.,
                    color,
                );
            } else {
                p.text(tab.center(), Align2::CENTER_CENTER, name, bold(14.), color);
            }
            if !active && enabled && response.clicked() {
                self.visit(page, state);
            }
        }
        self.find_button(ui, find);
        let trailing = |width: f32| actions.with_min_x(end - width);
        let status_area =
            |button: Rect| actions.with_max_x(button.left() - 8.).expand2(vec2(0., 4.));
        if let Some(view) = &mut self.solutions
            && view.practice_study().is_some()
        {
            let back = trailing(134.);
            let status_area = status_area(back);
            // Check Escape while an open disclosure still owns it.
            if view.back(ui, back) {
                self.paused = view.suspend();
                self.page = Page::Library;
            } else if !view.blind_status(ui, status_area)
                && let Some(study) = view.practice_study()
            {
                status::solved(ui, status_area, self.page, study, None);
            }
        } else if self.page == Page::Review {
            if actions.width() >= 390. {
                right(ui, pos2(end - 302., y), "On this Mac", 14., MUTED);
            }
        } else if self.page == Page::Equity {
            right(ui, pos2(end - 136., y), "Study stays unchanged", 14., MUTED);
        } else if matches!(self.page, Page::Tools | Page::Home) {
            right(ui, pos2(end - 6., y), "Calculated on this Mac", 14., MUTED);
        } else if self.page == Page::Library {
            let browse = if self.browsing {
                "Guides & spots"
            } else {
                "Flop reports"
            };
            if button(ui, trailing(294.).with_max_x(end - 158.), browse, None) {
                self.solutions = None;
                self.browsing = !self.browsing;
            }
            let title = if self.solutions.is_some() {
                "Guides & spots"
            } else {
                "Saved solutions"
            };
            if button(ui, trailing(150.), title, Some(MINT)) {
                self.browsing = false;
                self.solutions = if self.solutions.is_some() {
                    None
                } else {
                    Some(solutions::View::new(ui.ctx()))
                };
                ui.ctx().request_repaint();
            }
        } else {
            let save = trailing(100.);
            let reopened = matches!(state, State::Ready(s) if s.study.reopened);
            let notice = self.shelf.save_notice(ui, reopened);
            status::show(ui, status_area(save), self.page, state, notice);
            self.shelf.save_button(ui, save);
        }
        actions
    }
}

fn icon(p: &Painter, center: Pos2, page: Page, color: Color32) {
    let line = Stroke::new(1.7, color);
    let at = |x, y| center + vec2(x, y);
    match page {
        Page::Tools => {
            for (x, y) in [(-3., -5.), (4., 0.), (-1., 5.)] {
                p.line_segment([at(-8., y), at(8., y)], line);
                p.circle_filled(at(x, y), 2.5, color);
            }
        }
        Page::Review => {
            p.circle_stroke(center, 8.5, line);
            p.line_segment([at(0., -5.), center], line);
            p.line_segment([center, at(4., 2.)], line);
        }
        Page::Equity => {
            for (x, h) in [(-7., 7.), (0., 15.), (7., 11.)] {
                p.rect_filled(rect(at(x, 8.).x - 2., at(x, 8.).y - h, 4., h), 1, color);
            }
        }
        Page::Home => {
            p.add(Shape::line(
                vec![at(-6., 0.), at(0., -5.), at(6., 0.)],
                line,
            ));
            p.add(Shape::line(
                vec![at(-4., -1.), at(-4., 5.), at(4., 5.), at(4., -1.)],
                line,
            ));
        }
        Page::Study => {
            for x in [-5., 5.] {
                for y in [-5., 5.] {
                    p.rect_stroke(
                        Rect::from_center_size(at(x, y), Vec2::splat(6.)),
                        1,
                        line,
                        StrokeKind::Middle,
                    );
                }
            }
        }
        Page::Practice => {
            p.circle_stroke(center, 8.5, line);
            p.circle_stroke(center, 4.5, line);
            p.circle_filled(center, 1.5, color);
        }
        Page::Library => {
            for x in [-7., -2.] {
                p.line_segment([at(x, -8.), at(x, 8.)], Stroke::new(2.5, color));
            }
            p.line_segment([at(3., -7.), at(8., 8.)], Stroke::new(2.5, color));
        }
    }
}
