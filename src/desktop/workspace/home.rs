//! The launch example, lesson preview and any pending setup have separate lifetimes.
mod lesson;
mod start;
mod table;

use super::*;
use crate::desktop::model::Setup;
use chop_solver::cards::card_name;
pub(super) use lesson::Topic;
use start::{Destination, Menu};

#[derive(Default)]
pub(super) struct Home {
    pub(super) opened: bool,
    pub(super) pin: Option<solutions::Shortcut>,
    menu: Option<Menu>,
    primary: Option<Id>,
    pub(super) restore: Option<&'static str>,
    pub(super) launch: Option<Topic>,
}

impl Desk {
    pub(super) fn home(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
    ) -> Option<&'static library::Lesson> {
        let size = (body.size() - Vec2::splat(2. * gap)).min(vec2(1360., 820.));
        let r = Rect::from_center_size(body.center(), size);
        let links = r.with_min_y(r.bottom() - (size.y * 0.22).clamp(136., 158.));
        let top = r.with_max_y(links.top() - 38. - 2. * gap);
        let side = top.with_min_x(top.right() - top.width() * 0.34);
        let card = side.with_max_y(side.top() + (side.height() * 0.48).clamp(184., 230.));
        let busy = matches!(self.state, State::Running { .. });
        let home = &mut self.workspace.home;
        let paused = self.workspace.paused.as_deref();
        if home.pin.is_none() {
            home.primary = None;
        }
        let pin = home
            .pin
            .get_or_insert_with(|| solutions::Shortcut::new(ui.ctx(), paused.is_some()));
        let pinned = paused.is_some() || pin.visible();
        let waiting = busy || self.report.is_some();
        let resume_title = paused
            .and_then(|drill| drill.session.saved_position())
            .map(|(n, total)| format!("Resume question {n} of {total}"));
        let choose = if let Some((drill, title)) = paused.zip(resume_title.as_deref()) {
            match paused_card(ui, card, drill, pin, title) {
                Some(PausedAction::Resume) => {
                    self.workspace.solutions = Some(solutions::View::resume(
                        ui,
                        self.workspace.paused.take().unwrap(),
                    ));
                    self.workspace.page = Page::Practice;
                    ui.ctx().request_discard("Resume saved question");
                    return None;
                }
                Some(PausedAction::End) => {
                    self.workspace.paused = None;
                    home.pin = None;
                    home.restore = Some("Start lesson");
                    ui.ctx().request_discard("End saved drill");
                    return None;
                }
                Some(PausedAction::New) => true,
                None => false,
            }
        } else {
            pinned && pin.show(ui, card, waiting, &mut self.limits)
        };
        let pin_first = pin.available() && !waiting;
        let study_first = !pinned
            && (home.opened
                || matches!(&self.state, State::Editing | State::Failed(_))
                || matches!(&self.state, State::Ready(s) if s.study.reopened));
        let lesson_first = paused.is_none() && !pin_first && !study_first;
        let solve = lesson::show(
            ui,
            top.with_max_x(side.left() - gap),
            busy,
            home.launch.take(),
            lesson_first,
        );
        let study = if pinned {
            links.with_max_x(links.left() + side.width())
        } else {
            card
        };
        let (open, resume) = current(
            ui,
            study,
            &self.setup,
            &self.state,
            home.opened,
            study_first,
        );
        let start = start::links(ui, side.with_min_y(card.bottom() + gap));
        let tiles = if pinned {
            links.with_min_x(study.right() + gap)
        } else {
            links
        };
        let explore = shortcuts(
            ui,
            links,
            tiles,
            (top.bottom() + links.top()) * 0.5,
            self.workspace.review.is_some(),
        );
        // A pin can finish loading after arrival. Only move focus if the user
        // hasn't already navigated away from the previous main action.
        let main = resume_title.as_deref().unwrap_or(if pin_first {
            "Practice 5 questions"
        } else if study_first {
            open
        } else {
            "Start lesson"
        });
        let id = ui.make_persistent_id(main);
        if ui.is_enabled() && home.primary != Some(id) {
            ui.memory_mut(|m| {
                if home.primary.is_none() || home.primary == m.focused() {
                    m.request_focus(id);
                }
            });
            home.primary = Some(id);
        }
        if choose {
            self.workspace.visit(Page::Library, &mut self.state);
            self.workspace.browsing = false;
            self.workspace.solutions = Some(solutions::View::new(ui.ctx()));
            ui.ctx().request_discard("Choose a saved decision");
        } else if let Some(page) = explore.or(resume) {
            self.workspace.visit(page, &mut self.state);
            if page == Page::Library {
                self.workspace.browsing = false;
            }
            ui.ctx().request_discard("Open workspace");
        } else if let Some(destination) = home.choose(ui, start, &self.state) {
            match destination {
                Destination::Draft(setup) => {
                    self.parents.clear();
                    self.setup = *setup;
                    self.state = State::Editing;
                    self.workspace.visit(Page::Study, &mut self.state);
                }
                Destination::Saved => {
                    self.workspace.visit(Page::Library, &mut self.state);
                    self.workspace.browsing = false;
                    self.workspace.solutions = Some(solutions::View::new(ui.ctx()));
                }
                Destination::Practice => self.workspace.visit(Page::Practice, &mut self.state),
                Destination::Lesson(topic) => home.launch = Some(topic),
                Destination::Omaha => {
                    self.workspace.visit(Page::Tools, &mut self.state);
                    self.workspace
                        .tools
                        .get_or_insert_default()
                        .select(tools::Tool::OmahaLesson);
                }
            }
            ui.ctx().request_discard("Open Home selection");
        }
        solve
    }
}

enum PausedAction {
    Resume,
    End,
    New,
}

fn paused_card(
    ui: &mut Ui,
    area: Rect,
    drill: &SavedDrill,
    pin: &solutions::Shortcut,
    resume: &str,
) -> Option<PausedAction> {
    panel(ui, area);
    let r = area.shrink2(vec2(18., 15.));
    let status = pin.pin_status(drill);
    let badge = match status.as_str() {
        "Same pin" | "Checking pin…" => "Paused drill".to_owned(),
        _ => format!("Paused drill   ·   {status}"),
    };
    label(ui, r.min + vec2(0., 16.), &badge, 15., MINT);
    if button(
        ui,
        rect(r.right() - 100., r.top(), 100., 32.),
        "New drill…",
        None,
    ) {
        return Some(PausedAction::New);
    }
    let actions = r.with_min_y(r.bottom() - 42.);
    let name = r.with_min_y(r.top() + 36.).with_max_y(actions.top() - 28.);
    let mut job = text::LayoutJob::simple(drill.name.clone(), bold(18.), TEXT, name.width());
    job.wrap.max_rows = 2;
    let title = ui.painter().layout_job(job);
    if title.elided {
        ui.interact(name, ui.make_persistent_id("full name"), Sense::hover())
            .on_hover_text(&drill.name);
    }
    ui.painter().galley(
        name.left_center() - vec2(0., title.size().y * 0.5),
        title,
        TEXT,
    );
    let hint = "Same hand and score in this window";
    label(ui, pos2(r.left(), actions.top() - 18.), hint, 14., MUTED);
    readout(ui, name, "paused drill", || {
        format!("{badge}. {}. {hint}.", drill.name)
    });
    if button(ui, actions.with_max_x(r.right() - 92.), resume, Some(MINT)) {
        return Some(PausedAction::Resume);
    }
    button(ui, actions.with_min_x(r.right() - 83.), "End drill", None).then_some(PausedAction::End)
}

fn current(
    ui: &Ui,
    r: Rect,
    setup: &Setup,
    state: &State,
    opened: bool,
    primary: bool,
) -> (&'static str, Option<Page>) {
    use crate::desktop::model::display_chips;
    use chop_solver::tree::Kind;

    panel(ui, r);
    let inner = r.shrink2(vec2(18., (r.height() * 0.1).min(22.)));
    let reopened = matches!(state, State::Ready(s) if s.study.reopened);
    let active = opened || reopened;
    let title = if reopened {
        "Reopened Study"
    } else if opened {
        "Current Study"
    } else {
        "River example"
    };
    let open = if active {
        "Resume Study"
    } else {
        "Open example"
    };
    let (title, status, color, open) = match state {
        State::Ready(s) => {
            if s.current().hands.is_empty() {
                (title, "No live hands", GOLD, open)
            } else if on_target(s) {
                (title, "Target met", MINT, open)
            } else {
                (title, "Ungraded", GOLD, open)
            }
        }
        State::Running { input, .. } if **input != *setup => {
            ("Study draft", "Edits pending", GOLD, "Continue draft")
        }
        State::Running { .. } => (title, "Solving…", MINT, open),
        State::Editing => ("Study draft", "Unsolved", GOLD, "Continue draft"),
        State::Failed(_) => ("Study draft", "Solve failed", CORAL, "Check setup"),
    };
    let cards = |board: &[chop_solver::cards::Card]| {
        board
            .iter()
            .copied()
            .map(card_name)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (line, detail) = if let State::Ready(s) = state {
        let d = s.current();
        let price = d.actions.iter().find(|a| a.kind == Kind::Call).map_or_else(
            || "No bet yet".to_owned(),
            |a| format!("{} bb to call", display_chips(a.amount)),
        );
        let hint = if d.hands.is_empty() {
            "Pick a line with live hands in Study.".to_owned()
        } else if !on_target(s) {
            "Target missed. Practice has no grade.".to_owned()
        } else {
            format!("Pot {} bb   ·   {price}", display_chips(d.pot))
        };
        (
            format!("{}   ·   {} to act", cards(&s.study.board), d.position),
            hint,
        )
    } else {
        let hint = match state {
            State::Editing => "Solve in Study to practice.",
            State::Failed(_) => "Open Study to review the error.",
            _ => "Wait for the result to practice.",
        };
        (
            setup
                .cards()
                .map_or_else(|_| "Check the board in Study.".into(), |b| cards(&b)),
            hint.into(),
        )
    };
    let actions = inner.with_min_y(inner.bottom() - (r.height() * 0.247).clamp(36., 44.));
    let y = inner.top() + 10.;
    heading(ui, pos2(inner.left(), y), title, 18., TEXT);
    right(ui, pos2(inner.right(), y), status, 14., color);
    let mid = (y + actions.top()) * 0.5 + 5.;
    label(ui, pos2(inner.left(), mid - 11.), &line, 14., TEXT);
    label(ui, pos2(inner.left(), mid + 11.), &detail, 14., MUTED);
    readout(ui, inner.with_max_y(actions.top()), "Study summary", || {
        format!("{title}. {status}. {line}. {detail}")
    });
    let practice = playable(state);
    let read = if practice {
        actions.with_max_x(actions.left() + actions.width() * 0.43)
    } else {
        actions
    };
    if button(ui, read, open, primary.then_some(MINT)) {
        return (open, Some(Page::Study));
    }
    if practice {
        let name = if active {
            "Practice this Study"
        } else {
            "Practice example"
        };
        let b = button_response(ui, actions.with_min_x(read.right() + 8.), name, None);
        let hint = "Draw a fresh hand at this decision. Hands can repeat.";
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if b.on_hover_text(hint).clicked() {
            return (open, Some(Page::Practice));
        }
    }
    (open, None)
}

fn on_target(s: &Session) -> bool {
    s.study.stopped == Stop::Target
        && s.study.gap <= f64::from(s.study.solved.tree().spot().target_exploitability)
}

fn option(ui: &Ui, bounds: Rect, name: &str, selected: bool) -> bool {
    let b = hit(ui, bounds, name);
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, name));
    let p = ui.painter();
    if selected || b.hovered() {
        p.rect_filled(bounds, 8, if selected { rgb(28, 68, 67) } else { PANEL });
    }
    if selected {
        let y = bounds.bottom() - 3.;
        p.hline(
            bounds.center().x - 11. ..=bounds.center().x + 11.,
            y,
            Stroke::new(2., MINT),
        );
    }
    if b.has_focus() {
        outline(ui, bounds.expand(1.), 9, TEXT);
    }
    p.text(
        bounds.center(),
        Align2::CENTER_CENTER,
        name,
        bold(15.),
        if selected { MINT } else { TEXT },
    );
    b.clicked() && !selected
}

fn shortcuts(ui: &Ui, r: Rect, tiles: Rect, y: f32, resume_review: bool) -> Option<Page> {
    let pinned = tiles != r;
    let p = ui.painter();
    heading(ui, pos2(r.left(), y), "Explore", 19., TEXT);
    let x = r.right() - 192.;
    p.hline(r.left() + 88. ..=x - 158., y, Stroke::new(1., LINE));
    right(ui, pos2(x - 12., y), "Deck this session", 14., MUTED);
    let deck = Deck::current(ui);
    for (mode, name, left, width) in [
        (Deck::Classic, "Classic", x, 84.),
        (Deck::FourColor, "Four colors", x + 90., 102.),
    ] {
        let bounds = rect(left, y - 16., width, 32.);
        if option(ui, bounds, name, deck == mode) {
            mode.select(ui);
        }
    }
    let links = [
        (
            Page::Library,
            "Guides & spots",
            "Find lessons and saved spots.",
            GOLD,
        ),
        (
            Page::Equity,
            "Check equity",
            "Compare your chances of winning.",
            BLUE,
        ),
        (
            Page::Review,
            "Review hands",
            if resume_review {
                "Continue your review on this Mac."
            } else {
                "Grade a sample and try the decision."
            },
            CORAL,
        ),
        (
            Page::Tools,
            "More tools",
            "Study preflop and tournament play.",
            rgb(185, 158, 250),
        ),
    ];
    // Library remains available from the header and Open saved work.
    let r = tiles;
    let width = r.width() / (links.len() - usize::from(pinned)) as f32;
    let pad = (width * 0.09).min(24.);
    panel(ui, r);
    for (i, (page, name, hint, accent)) in links
        .into_iter()
        .filter(|link| !pinned || link.0 != Page::Library)
        .enumerate()
    {
        let tile = rect(r.left() + width * i as f32, r.top(), width, r.height());
        if i > 0 {
            p.vline(
                tile.left(),
                tile.top() + pad..=tile.bottom() - pad,
                Stroke::new(1., LINE),
            );
        }
        let inner = tile.shrink2(vec2(pad, tile.height() * 0.20));
        let b = hit(ui, tile, ("home", page));
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}. {hint}")));
        if b.hovered() || b.has_focus() {
            p.rect_filled(tile.shrink(3.), 12, PANEL.lerp_to_gamma(accent, 0.08));
        }
        if b.has_focus() {
            outline(ui, tile.shrink(3.), 12, TEXT);
        }
        let badge = Rect::from_min_size(inner.min, Vec2::splat(34.));
        p.rect_filled(badge, 10, PANEL.lerp_to_gamma(accent, 0.12));
        icon(p, badge.center(), page, accent);
        heading(ui, badge.right_center() + vec2(10., 0.), name, 17., TEXT);
        paragraph(
            ui,
            tile.shrink2(vec2(pad, 4.)).with_min_y(badge.bottom() + 12.),
            hint,
            MUTED,
        );
        if b.clicked() {
            return Some(page);
        }
    }
    None
}
