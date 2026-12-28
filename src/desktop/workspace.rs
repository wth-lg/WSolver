mod equity;
mod find;
mod flops;
mod home;
mod review;
mod tools;

use super::{Desk, Focus, Session, State, library, paint::*, saved::Shelf, solutions};
use eframe::egui::*;
use wsolver::{Stop, navigation::Method, postflop::sharing::Mode};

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

#[derive(Default)]
pub struct Workspace {
    page: Page,
    home: home::Home,
    find: Option<find::Find>,
    shelf: Shelf,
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
        if self.live_view(ui) {
            return;
        }
        if let Some(view) = &mut self.workspace.solutions {
            if let Some((setup, study)) = view.poll(ui) {
                self.release_live();
                self.parents.clear();
                self.setup = setup;
                self.state = State::Ready(Box::new(Session::new(study, None)));
                self.workspace.solutions = None;
                self.workspace.page = Page::Study;
            } else if view.practice_study().is_some() {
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
        self.workspace.find_task(ui, &mut self.state);
        self.workspace.header(ui, bar, &mut self.state);
        let busy = matches!(self.state, State::Running { .. });
        let mut open = None;
        match self.workspace.page {
            Page::Home => {
                let lesson = self.home(ui, body, gap);
                open = lesson.map(|l| (l.setup(), Some(Focus::Lesson(l))));
            }
            Page::Study | Page::Practice => {
                if let Some(view) = &mut self.workspace.solutions {
                    view.show(ui, body, busy, &mut self.limits);
                } else {
                    self.spot_view(ui, body, gap);
                }
            }
            Page::Tools => {
                self.workspace
                    .tools
                    .get_or_insert_default()
                    .show(ui, body, gap, &self.setup)
            }
            Page::Review => {
                open = self
                    .workspace
                    .review
                    .get_or_insert_with(review::Table::new)
                    .show(ui, body, gap, bar, busy || self.report.is_some())
                    .map(|(setup, focus)| (setup, Some(focus)));
            }
            Page::Equity => {
                let copy = button(
                    ui,
                    rect(bar.right() - 144., bar.center().y - 18., 124., 36.),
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
                    view.show(ui, body, busy || self.report.is_some(), &mut self.limits);
                } else if self.workspace.browsing {
                    open = self
                        .workspace
                        .flops
                        .get_or_insert_default()
                        .show(ui, body, gap, &self.setup, busy || self.report.is_some())
                        .map(|setup| (setup, None));
                } else {
                    open = library::show(ui, body, &mut self.workspace.shelf, busy)
                        .map(|(setup, lesson)| (setup, lesson.map(Focus::Lesson)));
                }
            }
        }
        if let Some((setup, focus)) = open {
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

fn playable(state: &State) -> bool {
    matches!(state, State::Ready(s) if !s.current().hands.is_empty())
}

impl Workspace {
    fn visit(&mut self, page: Page, state: &mut State) {
        self.page = page;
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

    fn header(&mut self, ui: &Ui, r: Rect, state: &mut State) {
        let p = ui.painter();
        let y = r.center().y;
        let mark = rect(r.left() + 11., y - 24., 154., 48.);
        let home = hit(ui, mark, Page::Home);
        home.widget_info(|| WidgetInfo::selected(Role::Tab, true, self.page == Page::Home, "Home"));
        if home.clicked() {
            self.visit(Page::Home, state);
        }
        let hot = home.hovered() || home.has_focus();
        if hot {
            p.rect_filled(mark, 9, PANEL);
        }
        brand(ui, pos2(r.left() + 22., y - 18.));
        let color = if hot || self.page == Page::Home {
            MINT
        } else {
            MUTED
        };
        icon(p, pos2(r.left() + 73., y + 13.), Page::Home, color);
        heading(ui, pos2(r.left() + 84., y + 13.), "Home", 12., color);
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
        let save = rect(r.right() - 128., y - 18., 108., 36.);
        // Shelf draws its temporary “Saved” label just left of the button.
        let status_end = save.left() - 72.;
        let status_area = rect(status_end - 208., y - 22., 208., 44.);
        let step = ((status_area.left() - start) / pages.len() as f32).min(112.);
        for (i, (page, name)) in pages.into_iter().enumerate() {
            let tab = rect(start + i as f32 * step, y - 19., step - 4., 38.);
            let active = self.page == page;
            let enabled = page != Page::Practice || playable;
            let response = enabled.then(|| hit(ui, tab, page));
            if !enabled {
                ui.interact(tab, ui.make_persistent_id(page), Sense::hover())
                    .on_hover_text(
                        "Solve a spot and select a decision with live hands to practice.",
                    );
            }
            if let Some(tab) = &response {
                tab.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, name));
            }
            let hot = response
                .as_ref()
                .is_some_and(|b| b.hovered() || b.has_focus());
            let color = if active {
                MINT
            } else if hot {
                TEXT
            } else if enabled {
                MUTED
            } else {
                rgb(102, 117, 138)
            };
            if hot {
                p.rect_filled(tab, 9, PANEL);
            }
            if active {
                p.rect_filled(
                    rect(tab.left() + 8., r.bottom() - 5., tab.width() - 16., 3.),
                    1,
                    MINT,
                );
            }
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
            if !active && response.is_some_and(|b| b.clicked()) {
                self.visit(page, state);
            }
        }
        if let Some(view) = &mut self.solutions
            && let Some(study) = view.practice_study()
        {
            study_status(ui, status_area, study);
            if button(
                ui,
                rect(r.right() - 174., y - 18., 154., 36.),
                "Back to solutions",
                None,
            ) {
                view.back();
                self.page = Page::Library;
            }
        } else if self.page == Page::Review {
            right(
                ui,
                pos2(r.right() - 166., y),
                "On this Mac only",
                14.,
                MUTED,
            );
        } else if self.page == Page::Equity {
            right(
                ui,
                pos2(r.right() - 162., y),
                "Study stays unchanged",
                14.,
                MUTED,
            );
        } else if matches!(self.page, Page::Tools | Page::Home) {
            right(
                ui,
                pos2(r.right() - 178., y),
                "Calculated on this Mac",
                14.,
                MUTED,
            );
            self.find_button(ui, rect(r.right() - 158., y - 18., 138., 36.));
        } else if self.page == Page::Library {
            let browse = if self.browsing {
                "Guides & spots"
            } else {
                "Flop reports"
            };
            if button(ui, rect(r.right() - 316., y - 18., 136., 36.), browse, None) {
                self.solutions = None;
                self.browsing = !self.browsing;
            }
            let title = if self.solutions.is_some() {
                "Guides & spots"
            } else {
                "Saved solutions"
            };
            if button(
                ui,
                rect(r.right() - 170., y - 18., 150., 36.),
                title,
                Some(MINT),
            ) {
                self.browsing = false;
                self.solutions = if self.solutions.is_some() {
                    None
                } else {
                    Some(solutions::View::new(ui.ctx()))
                };
                ui.ctx().request_repaint();
            }
        } else {
            status(ui, status_area, state);
            let reopened = matches!(state, State::Ready(s) if s.study.reopened);
            self.shelf.save_button(ui, save, reopened);
        }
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

fn status(ui: &Ui, area: Rect, state: &State) {
    let State::Ready(s) = state else {
        let (text, color) = match state {
            State::Running { .. } => ("Solving locally…", MINT),
            State::Failed(_) => ("Check setup", CORAL),
            _ => ("Setup changed", MUTED),
        };
        right(ui, area.right_center(), text, 14., color);
        return;
    };
    study_status(ui, area, &s.study);
}

fn study_status(ui: &Ui, area: Rect, study: &super::model::Study) {
    let (reason, col) = match study.stopped {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Iteration limit", GOLD),
        Stop::Deadline => ("Time limit", GOLD),
    };
    let gap = if !study.gap.is_finite() || study.gap < 0. {
        "Gap unavailable".to_string()
    } else if study.gap > 0. && study.gap < 0.001 {
        "Gap  <0.001% pot".to_string()
    } else if study.gap >= 1000. {
        format!("Gap  {:.2e}% pot", study.gap)
    } else {
        format!("Gap  {:.3}% pot", study.gap)
    };
    let b = hit(ui, area, "solve details");
    let p = ui.painter();
    if b.hovered() || b.has_focus() {
        p.rect_filled(area, 8, PANEL);
    }
    let title = area.left_center() - vec2(0., 9.);
    let end = area.right_center() + vec2(0., 9.);
    p.circle_filled(title + vec2(11., 0.), 4., col);
    let outcome = if matches!(study.stopped, Stop::Target) {
        if let Method::Compact(info) = study.solved.method() {
            right(
                ui,
                pos2(area.right() - 10., title.y),
                format!("Compact · {}", super::model::schedule_name(info.schedule)),
                12.,
                MUTED,
            );
        }
        reason
    } else {
        right(ui, pos2(area.right() - 10., title.y), reason, 12., MUTED);
        "Target missed"
    };
    heading(ui, title + vec2(21., 0.), outcome, 13., col);
    label(ui, title + vec2(21., 18.), &gap, 13., TEXT);
    p.add(Shape::line(
        vec![
            end - vec2(19., 2.),
            end - vec2(15., -2.),
            end - vec2(11., 2.),
        ],
        Stroke::new(1.7, MUTED),
    ));
    Popup::menu(&b).frame(Frame::new().inner_margin(17).corner_radius(12).fill(PANEL).stroke(Stroke::new(1.,LINE))).show(|ui|{
        if let Method::Compact(info) = study.solved.method() {
            compact_details(ui, info, study.solved.tree().spot().target_exploitability, &gap, reason, col);
            return;
        }
        let (_,r)=ui.allocate_space(vec2(272.,132.));
        let min=r.min;
        heading(ui,min+vec2(0.,9.),"Solve details",18.,TEXT);
        right(ui,r.right_top()+vec2(0.,9.),reason,14.,col);
        let memory=if study.mib<0.01 { format!("{:.1} KiB",study.mib*1024.) } else {format!("{:.2} MiB",study.mib)};
        label(ui,min+vec2(0.,42.),format!("{} iterations   ·   Est. {memory}",study.iterations),14.,TEXT);
        paragraph(ui,r.with_min_y(r.top()+66.),format!("{gap}. This estimates how much a player can gain by adjusting to the other strategy. Smaller is closer to equilibrium."), MUTED);
    });
}

fn compact_details(
    ui: &mut Ui,
    info: &wsolver::navigation::CompactInfo,
    target: f32,
    gap: &str,
    reason: &str,
    color: Color32,
) {
    let (_, r) = ui.allocate_space(vec2(350., 235.));
    let schedule = super::model::schedule_name(info.schedule);
    let pos = |y| r.min + vec2(0., y);
    heading(
        ui,
        pos(9.),
        format!("Compact solver · {schedule}"),
        18.,
        TEXT,
    );
    right(ui, r.right_top() + vec2(0., 9.), reason, 14., color);
    let target = if !(0.001..1000.).contains(&target) {
        format!("{target:.2e}")
    } else {
        target.to_string()
    };
    heading(
        ui,
        pos(42.),
        format!("{gap}   ·   Target {target}%"),
        15.,
        color,
    );
    let progress = info.progress;
    let unit = if progress.iterations == 1 {
        "iteration"
    } else {
        "iterations"
    };
    let elapsed = if progress.seconds < 0.001 {
        "<1 ms".to_owned()
    } else {
        format!("{:.3} s", progress.seconds)
    };
    label(
        ui,
        pos(67.),
        format!(
            "{} {unit}   ·   {elapsed} to checkpoint",
            progress.iterations
        ),
        14.,
        TEXT,
    );
    let sharing = match (info.requested, info.storage) {
        (Mode::Physical, _) => "Kept separate as requested",
        (Mode::Suits, Mode::Physical) => "Requested, none eligible",
        (Mode::Suits, Mode::Suits) => "Requested and used",
    };
    let memory = |bytes| super::limits::memory(bytes as f64 / 1048576.);
    for (i, (name, value)) in [
        ("Suit sharing", sharing.to_owned()),
        ("Training tables", memory(info.payload_bytes)),
        (
            "Tables without sharing",
            memory(info.physical_payload_bytes),
        ),
        ("Solver estimate", memory(info.estimated_bytes)),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 104. + i as f32 * 28.;
        label(ui, pos(y), name, 14., MUTED);
        right(ui, pos2(r.right(), pos(y).y), value, 14., TEXT);
    }
    label(
        ui,
        pos(224.),
        "Includes reports. The app can use more memory.",
        14.,
        MUTED,
    );
}
