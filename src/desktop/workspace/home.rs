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
        let inset = vec2(gap.max(16.), gap);
        let size = (body.size() - inset * 2.).min(vec2(1360., 820.));
        let gap = gap + 4.;
        let r = Rect::from_center_size(body.center(), size);
        let links = r.with_min_y(r.bottom() - (size.y * 0.21).clamp(132., 148.));
        let top = r.with_max_y(links.top() - 32. - 2. * gap);
        let side = top.with_min_x(top.right() - (top.width() - gap) * 0.344);
        let card = side.with_max_y(side.top() + (side.height() * 0.48).clamp(188., 226.));
        let busy = matches!(self.state, State::Running { .. });
        let home = &mut self.workspace.home;
        let paused = self.workspace.paused.as_deref();
        if home.pin.is_none() {
            home.primary = None;
            home.restore = None;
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
        // The automatic example is still the same shortcut when the answer arrives.
        let fresh = !pinned
            && !study_first
            && self.setup == self.example
            && !matches!(&self.state, State::Running { input, .. } if **input != self.setup);
        let cash = &mut self.workspace.cash;
        let (open, resume, start) = if fresh {
            let row = side.with_min_y(side.bottom() - 44.);
            let caption = row.translate(vec2(0., -row.height()));
            let start = start::links(
                ui,
                side.with_max_y(caption.top()),
                cash,
                #[cfg(target_os = "macos")]
                self.live.is_some(),
            );
            let title = "Another hand in Study";
            label(ui, caption.left_center(), title, 15., MUTED);
            readout(ui, caption, "Study summary", || title.into());
            let open = "Open example";
            let practice = playable(&self.state).then_some("Practice example");
            let resume = study_actions(ui, row, open, false, practice, busy);
            (open, resume, start)
        } else {
            let (open, resume) = current(
                ui,
                study,
                &self.setup,
                &self.state,
                home.opened,
                study_first,
            );
            let start = start::links(
                ui,
                side.with_min_y(card.bottom() + gap),
                cash,
                #[cfg(target_os = "macos")]
                self.live.is_some(),
            );
            (open, resume, start)
        };
        let tiles = if pinned {
            links.with_min_x(study.right() + gap)
        } else {
            links
        };
        let y = (top.bottom() + links.top()) * 0.5;
        let play = quick_play(ui, links, y);
        let explore = shortcuts(ui, links, tiles, y, self.workspace.review.is_some());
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
        if ui.is_enabled()
            && home.primary != Some(id)
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            ui.memory_mut(|m| {
                if home.primary.is_none() || home.primary == m.focused() {
                    m.request_focus(id);
                }
            });
            home.primary = Some(id);
        }
        let start = if choose {
            Some(start::Link::Saved)
        } else {
            start
        };
        if let Some(tool) = play {
            self.workspace.visit(Page::Tools, &mut self.state);
            self.workspace.tools.get_or_insert_default().select(tool);
            ui.ctx().request_discard("Open a private deal");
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
                #[cfg(target_os = "macos")]
                Destination::Progress if self.live.is_some() => {
                    self.workspace.visit(Page::Study, &mut self.state)
                }
                #[cfg(target_os = "macos")]
                Destination::Progress => {
                    let blocked = waiting
                        || self.retiring.is_some()
                        || ui.data(|data| {
                            data.get_temp::<std::sync::Weak<()>>(Id::unique("What if worker"))
                                .is_some_and(|job| job.strong_count() > 0)
                        });
                    self.progress =
                        Some(crate::desktop::live::progress::Panel::open(false, blocked));
                    home.restore = Some("Saved progress");
                }
                Destination::Practice => self.workspace.visit(Page::Practice, &mut self.state),
                Destination::Five => {
                    self.workspace.visit(Page::Practice, &mut self.state);
                    if let State::Ready(session) = &mut self.state {
                        session.five_hands(ui);
                    }
                }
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
        _ => format!("Paused · {status}"),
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
    let compact = r.height() < 175.;
    let inner = r.shrink2(vec2(18., if compact { 14. } else { 21. }));
    let reopened = matches!(state, State::Ready(s) if s.study.reopened);
    let active = opened || reopened;
    let title = if reopened {
        "Reopened Study"
    } else if opened {
        "Current Study"
    } else {
        "Study example"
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
            State::Editing => "Finish your setup, then solve in Study.",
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
    let y = inner.top() + 11.;
    heading(
        ui,
        pos2(inner.left(), y),
        title,
        if compact { 18. } else { 21. },
        TEXT,
    );
    right(ui, pos2(inner.right(), y), status, 14., color);
    let mid = (y + actions.top()) * 0.5 + 5.;
    let text = if compact { 14. } else { 15. };
    let dy = if compact { 10. } else { 13. };
    label(ui, pos2(inner.left(), mid - dy), &line, text, TEXT);
    label(ui, pos2(inner.left(), mid + dy), &detail, text, MUTED);
    readout(ui, inner.with_max_y(actions.top()), "Study summary", || {
        format!("{title}. {status}. {line}. {detail}")
    });
    let practice = playable(state).then_some(if active {
        "Practice this Study"
    } else {
        "Practice example"
    });
    (
        open,
        study_actions(ui, actions, open, primary, practice, false),
    )
}

fn study_actions(
    ui: &Ui,
    actions: Rect,
    open: &str,
    primary: bool,
    practice: Option<&str>,
    loading: bool,
) -> Option<Page> {
    let read = if practice.is_some() || loading {
        actions.with_max_x(actions.left() + actions.width() * 0.43)
    } else {
        actions
    };
    if button(ui, read, open, primary.then_some(MINT)) {
        return Some(Page::Study);
    }
    if let Some(name) = practice {
        let b = button_response(ui, actions.with_min_x(read.right() + 8.), name, None);
        let hint = "Draw a fresh hand at this decision. Hands can repeat.";
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if b.on_hover_text(hint).clicked() {
            return Some(Page::Practice);
        }
    } else if loading {
        right(
            ui,
            actions.right_center(),
            "Preparing practice…",
            14.,
            MUTED,
        );
    }
    None
}

pub(super) fn on_target(s: &Session) -> bool {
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

fn quick_play(ui: &Ui, r: Rect, y: f32) -> Option<tools::Tool> {
    use tools::Tool;
    let left = r.left() + 93.;
    let right = r.right() - if r.width() < 1080. { 255. } else { 350. };
    if right - left < 431. {
        return None;
    }
    let choices = [
        (
            Tool::CallDrill,
            "Call or fold?",
            "Face the same bet with five hands and compare your choices.",
        ),
        (
            Tool::FlopDrill,
            "Play a flop",
            "Try one round with king–queen. No betting on later streets.",
        ),
        (
            Tool::ThroughDrill,
            "Play to river",
            "Play up to three rounds with the same cards. Review each choice.",
        ),
        (
            Tool::JointStudy,
            "Study turn",
            "Compare the same turn with and without river bets. Follow the action or try five hands.",
        ),
        (
            Tool::Deep,
            "Deep preflop",
            "Start with a 4-bet, set up your own preflop table or return to your last calculation.",
        ),
        (
            Tool::SavedDrills,
            "Saved drills",
            "Continue a saved decision, replay the same questions or draw fresh hands.",
        ),
        (
            Tool::TurnLab,
            "Turn lab",
            "Compare two pots, solve both streets and practice a turn or river decision.",
        ),
        (
            Tool::FlopLab,
            "Flop lab",
            "Compare two flop setups. Check the cards and the memory needed to play all three streets.",
        ),
    ];
    let count = choices.len() as f32;
    let space = right - left - 7. * (count - 1.);
    let measure = |size| {
        choices.map(|(_, title, _)| {
            ui.painter()
                .layout_no_wrap(title.into(), bold(size), TEXT)
                .size()
                .x
                .ceil()
        })
    };
    let (font, widths) = [15., 14., 13., 12.]
        .into_iter()
        .map(|size| (size, measure(size)))
        .find(|(_, widths)| widths.iter().sum::<f32>() + 13. * count <= space)
        .unwrap_or_else(|| (12., measure(12.)));
    let padding = ((space - widths.iter().sum::<f32>()) / count).min(57.);
    let mut next = left;
    for (i, (tool, title, hint)) in choices.into_iter().enumerate() {
        let w = widths[i] + padding;
        let tile = rect(next, y - 17., w, 34.);
        next += w + 7.;
        let hot = hit(ui, tile, title);
        hot.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        ui.ctx()
            .accesskit_node_builder(hot.id, |n| n.set_description(hint));
        let over = hot.hovered() || hot.has_focus();
        let shade = match tool {
            Tool::CallDrill => MINT,
            Tool::TurnLab => GOLD,
            Tool::FlopLab => MINT,
            _ => BLUE,
        };
        let fill = PANEL.lerp_to_gamma(shade, if over { 0.22 } else { 0.09 });
        ui.painter().rect_filled(tile, 8, fill);
        let color = if over { TEXT } else { shade };
        ui.painter().text(
            tile.center(),
            Align2::CENTER_CENTER,
            title,
            bold(font),
            color,
        );
        if hot.has_focus() {
            outline(ui, tile.expand(1.), 9, TEXT);
        }
        if hot.on_hover_text(hint).clicked() {
            return Some(tool);
        }
    }
    let end = next - 7.;
    if right - end > 24. {
        ui.painter()
            .hline(end + 16. ..=right, y, Stroke::new(1., LINE));
    }
    None
}

fn shortcuts(ui: &Ui, r: Rect, tiles: Rect, y: f32, resume_review: bool) -> Option<Page> {
    let p = ui.painter();
    heading(ui, pos2(r.left(), y), "Explore", 19., TEXT);
    let x = r.right() - 192.;

    let caption = if r.width() < 1080. {
        "Deck"
    } else {
        "Deck this session"
    };
    right(ui, pos2(x - 12., y), caption, 14., MUTED);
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
            "Lessons and saved setups",
            GOLD,
        ),
        (
            Page::Equity,
            "Check equity",
            "See your chance of winning",
            BLUE,
        ),
        (
            Page::Review,
            "Review hands",
            if resume_review {
                "Continue your review"
            } else {
                "Try a sample or import hands"
            },
            CORAL,
        ),
        (
            Page::Tools,
            "More tools",
            "Preflop and tournament play",
            rgb(185, 158, 250),
        ),
    ];
    let width = tiles.width() / links.len() as f32;
    let edge = |i: usize| tiles.left() + width * i as f32;
    let stacked = width < 210.;
    let pad = (width * 0.09).min(24.);
    panel(ui, tiles);
    for (i, (page, name, hint, accent)) in links.into_iter().enumerate() {
        let tile = tiles.with_min_x(edge(i)).with_max_x(edge(i + 1));
        if i > 0 {
            p.vline(
                tile.left(),
                tile.top() + pad..=tile.bottom() - pad,
                Stroke::new(1., LINE),
            );
        }
        let inner = tile.shrink2(vec2(pad, if stacked { 16. } else { tile.height() * 0.2 }));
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
        let (at, font, top) = if stacked {
            (
                badge.left_bottom() + vec2(0., 19.),
                16.,
                badge.bottom() + 36.,
            )
        } else {
            (
                badge.right_center() + vec2(10., 0.),
                18.,
                badge.bottom() + 12.,
            )
        };
        heading(ui, at, name, font, TEXT);
        paragraph(ui, tile.shrink2(vec2(pad, 4.)).with_min_y(top), hint, MUTED);
        if b.clicked() {
            return Some(page);
        }
    }
    None
}
