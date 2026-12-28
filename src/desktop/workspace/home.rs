//! The launch example, lesson preview and any pending setup have separate lifetimes.
mod lesson;
mod start;
mod table;

use super::*;
use crate::desktop::model::Setup;
use chop_solver::cards::card_name;
use start::{Destination, Menu};

#[derive(Default)]
pub(super) struct Home {
    pub(super) opened: bool,
    pub(super) pin: Option<solutions::Shortcut>,
    menu: Option<Menu>,
    restore: Option<&'static str>,
    launch: Option<lesson::Topic>,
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
        let links = r.with_min_y(r.bottom() - (size.y * 0.25).clamp(156., 198.));
        let top = r.with_max_y(links.top() - (size.y * 0.09).max(54.));
        let side = top.with_min_x(top.right() - top.width() * 0.33);
        let study = side.with_min_y(side.bottom() - (side.height() * 0.38).min(192.));
        let busy = matches!(self.state, State::Running { .. });
        let home = &mut self.workspace.home;
        let pin = home
            .pin
            .get_or_insert_with(|| solutions::Shortcut::new(ui.ctx()));
        let mut tiles = links;
        let mut choose = false;
        if pin.visible() {
            let card = links.with_max_x(links.left() + (links.width() * 0.34).min(420.));
            tiles = links.with_min_x(card.right() + gap);
            choose = pin.show(ui, card, busy || self.report.is_some(), &mut self.limits);
        }
        let solve = lesson::show(
            ui,
            top.with_max_x(side.left() - gap),
            busy,
            home.launch.take(),
        );
        let start = start::links(ui, side.with_max_y(study.top() - gap));
        let resume = current(ui, study, &self.setup, &self.state, home.opened);
        let explore = shortcuts(
            ui,
            links,
            tiles,
            &self.state,
            self.workspace.review.is_some(),
            home.opened,
        );
        if choose {
            self.workspace.visit(Page::Library, &mut self.state);
            self.workspace.browsing = false;
            self.workspace.solutions = Some(solutions::View::new(ui.ctx()));
            ui.ctx().request_discard("Choose a saved decision");
        } else if let Some(page) = explore.or(resume.then_some(Page::Study)) {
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
                Destination::Library { solutions } => {
                    self.workspace.visit(Page::Library, &mut self.state);
                    self.workspace.browsing = false;
                    if solutions {
                        self.workspace.solutions = Some(solutions::View::new(ui.ctx()));
                    }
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

fn current(ui: &Ui, r: Rect, setup: &Setup, state: &State, opened: bool) -> bool {
    panel(ui, r);
    let inner = r.shrink((r.height() * 0.13).min(24.));
    let (title, status, color) = match state {
        State::Ready(session) => {
            let title = if session.study.reopened {
                "Reopened study"
            } else if opened {
                "Current study"
            } else {
                "Example study"
            };
            if session.study.stopped == Stop::Target {
                (title, "Target met", MINT)
            } else {
                (title, "Target missed", GOLD)
            }
        }
        State::Running { input, .. } if **input != *setup => ("Study draft", "Edits pending", GOLD),
        State::Running { .. } => (
            if opened {
                "Current study"
            } else {
                "Example study"
            },
            "Solving…",
            MINT,
        ),
        State::Editing => ("Study draft", "Unsolved", GOLD),
        State::Failed(_) => ("Study draft", "Solve failed", CORAL),
    };
    let y = inner.top() + 10.;
    heading(ui, pos2(inner.left(), y), title, 18., TEXT);
    right(ui, pos2(inner.right(), y), status, 14., color);
    let action = inner.with_min_y(inner.bottom() - (inner.height() * 0.39).min(44.));
    let description = if !opened {
        "See a strategy for a different river.".to_owned()
    } else if let State::Ready(session) = state {
        format!(
            "{}   ·   {} to act",
            session
                .study
                .board
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join(" "),
            session.current().position
        )
    } else {
        match setup.cards() {
            Ok(cards) => cards
                .into_iter()
                .map(card_name)
                .collect::<Vec<_>>()
                .join(" "),
            Err(_) => "Check the board in Study.".to_owned(),
        }
    };
    label(
        ui,
        pos2(inner.left(), (y + 10. + action.top()) * 0.5),
        description,
        14.,
        MUTED,
    );
    let name = if opened {
        "Resume Study"
    } else {
        "Open example"
    };
    lesson::choice(ui, action, name, false)
}

fn shortcuts(
    ui: &Ui,
    r: Rect,
    tiles: Rect,
    state: &State,
    resume_review: bool,
    opened: bool,
) -> Option<Page> {
    let practice = playable(state);
    let pinned = tiles != r;
    let p = ui.painter();
    let y = r.top() - 24.;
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
        if lesson::choice(ui, bounds, name, deck == mode) && mode != deck {
            mode.select(ui);
        }
    }
    let links = [
        (
            Page::Practice,
            if pinned {
                "Study practice"
            } else {
                "Practice a hand"
            },
            if !practice {
                "Solve a spot to try a decision here."
            } else if matches!(state, State::Ready(s) if s.study.stopped != Stop::Target) {
                "Try this provisional result without a grade."
            } else {
                if opened {
                    "Try a decision from your study."
                } else {
                    "Try a decision from the river example."
                }
            },
            MINT,
        ),
        (
            Page::Library,
            "Open Library",
            "Find guided lessons and saved spots.",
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
            "Explore preflop play and tournament risk.",
            rgb(185, 158, 250),
        ),
    ];
    // Library remains available from the header and Open saved work.
    let r = tiles;
    let width = r.width() / (links.len() - usize::from(pinned)) as f32;
    let pad = (width * 0.095).min(26.);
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
        let inner = tile.shrink(pad);
        let enabled = page != Page::Practice || practice;
        let link = enabled.then(|| hit(ui, tile, ("home", page)));
        if let Some(b) = &link {
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            if b.hovered() || b.has_focus() {
                p.rect_filled(tile.shrink(3.), 12, PANEL.lerp_to_gamma(accent, 0.08));
            }
            if b.has_focus() {
                outline(ui, tile.shrink(3.), 12, TEXT);
            }
            p.arrow(
                inner.right_top() + vec2(-19., 18.),
                vec2(17., 0.),
                Stroke::new(1.6, MUTED),
            );
        }
        let color = if enabled { accent } else { MUTED };
        let badge = Rect::from_min_size(inner.min, Vec2::splat(36.));
        p.rect_filled(badge, 10, PANEL.lerp_to_gamma(color, 0.12));
        icon(p, badge.center(), page, color);
        let title = inner.top() + inner.height() * 0.5;
        heading(
            ui,
            pos2(inner.left(), title),
            name,
            17.,
            if enabled { TEXT } else { MUTED },
        );
        paragraph(
            ui,
            tile.shrink2(vec2(pad, 4.)).with_min_y(title + 17.),
            hint,
            MUTED,
        );
        if link.is_some_and(|b| b.clicked()) {
            return Some(page);
        }
    }
    None
}
