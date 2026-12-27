//! Home only reads the current study. The lesson owns its own progress.
mod table;

use super::*;
use crate::desktop::model::Setup;

pub(super) fn show(
    ui: &Ui,
    body: Rect,
    gap: f32,
    setup: &Setup,
    state: &State,
) -> (Option<Page>, bool) {
    let size = (body.size() - vec2(2. * gap, 2. * gap)).min(vec2(1360., 820.));
    let r = Rect::from_center_size(body.center(), size);
    let links = r.with_min_y(r.bottom() - (size.y * 0.25).clamp(156., 198.));
    let top = r.with_max_y(links.top() - (size.y * 0.09).max(54.));
    let study = top.with_min_x(top.right() - top.width() * 0.33);
    let feature = top.with_max_x(study.left() - gap);
    let start = lesson(ui, feature);
    let resume = current(ui, study, setup, state);
    let page = shortcuts(ui, links, state);
    (page.or(resume.then_some(Page::Study)), start)
}

fn lesson(ui: &Ui, r: Rect) -> bool {
    let p = ui.painter();
    let pad = (r.width() * 0.046).min(42.);
    let x = r.left() + pad;
    let y = r.center().y;
    let scale = (r.width() / 690.).clamp(0.93, 1.1);
    let art = r.with_min_x(r.center().x - 5.).shrink2(vec2(14., 18.));
    p.rect_filled(r, 18, rgb(19, 38, 46));
    outline(ui, r, 18, rgb(39, 77, 81));
    table::draw(ui, art);

    heading(ui, pos2(x, y - 134. * scale), "FIRST LESSON", 13., MINT);
    label(ui, pos2(x + 116., y - 134. * scale), "3 steps", 14., MUTED);
    heading(
        ui,
        pos2(x, y - 82. * scale),
        library::CATCH.title,
        40. * scale,
        TEXT,
    );
    let copy = |offset, text: &str| {
        let at = pos2(x, y + offset * scale);
        let text = p.layout(
            text.into(),
            FontId::proportional(17. * scale),
            TEXT,
            art.left() - x - 14.,
        );
        p.galley(at, text, TEXT);
    };
    copy(
        -40.,
        "You hold two queens. A bet of 10 big blinds (bb) doubles the pot to 20.",
    );
    copy(24., "How often must you win to break even on a call?");
    let cta = Rect::from_center_size(pos2(x + 85., y + 119. * scale), vec2(170., 48.));
    let action = hit(ui, cta, "start lesson");
    action.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Start lesson"));
    let hot = action.hovered() || action.has_focus();
    p.rect_filled(
        cta,
        10,
        if hot {
            MINT.lerp_to_gamma(TEXT, 0.2)
        } else {
            MINT
        },
    );
    heading(
        ui,
        cta.left_center() + vec2(20., 0.),
        "Start lesson",
        16.,
        INK,
    );
    p.arrow(
        cta.right_center() - vec2(40., 0.),
        vec2(19., 0.),
        Stroke::new(2., INK),
    );
    action.clicked()
}

fn current(ui: &Ui, r: Rect, setup: &Setup, state: &State) -> bool {
    panel(ui, r);
    let inner = r.shrink((r.width() * 0.067).min(30.));
    let x = inner.left();
    let y = inner.top();
    let w = inner.width();
    let draft;
    let cards = if let State::Ready(session) = state {
        &session.study.board
    } else {
        draft = setup.cards().unwrap_or_default();
        &draft
    };
    heading(ui, pos2(x, y + 13.), "Current study", 22., TEXT);
    let street = match cards.len() {
        3 => "Flop",
        4 => "Turn",
        5 => "River",
        _ => "Draft",
    };
    right(ui, pos2(inner.right(), y + 13.), street, 15., MINT);
    let cw = ((w - 28.) / 5.).min(inner.height() * 0.16);
    let h = cw * 1.33;
    let top = y + inner.height() * 0.145;
    for i in 0..5 {
        let slot = rect(x + (w - cw) * i as f32 / 4., top, cw, h);
        if let Some(&c) = cards.get(i) {
            card(ui, slot, c);
        } else {
            outline(ui, slot, 7, LINE);
        }
    }
    let note = pos2(x, top + h + 35.);
    let button_area = inner.with_min_y(inner.bottom() - 44.);
    let message = match state {
        State::Ready(session) => {
            let node = session.current();
            let position = format!("{} to act", node.position);
            heading(ui, note, position, 17., TEXT);
            let amounts = node.amounts();
            let line = if let Some((_, last)) = node.path.last() {
                format!("{last}   ·   {amounts}")
            } else {
                amounts
            };
            let mut summary = text::LayoutJob::simple(line, FontId::proportional(14.), MUTED, w);
            summary.wrap.max_rows = 2;
            let p = ui.painter();
            p.galley(note + vec2(0., 16.), p.layout_job(summary), MUTED);
            let details = rect(x, button_area.top() - 60., w, 44.);
            p.rect_filled(details, 8, WELL);
            status(ui, details, state);
            "Resume Study"
        }
        _ => {
            let (title, hint, col) = match state {
                State::Running { input, .. } if **input != *setup => (
                    "Setup changed",
                    "The previous solve is finishing. Solve again to use your changes.",
                    GOLD,
                ),
                State::Running { .. } => (
                    "Solving locally…",
                    "You can follow the solve in Study or start the lesson while you wait.",
                    MINT,
                ),
                State::Failed(_) => (
                    "Solve failed",
                    "Open Study to check the error and adjust your setup.",
                    CORAL,
                ),
                _ if cards.is_empty() => (
                    "Check the board",
                    "Use three to five different cards in Study.",
                    CORAL,
                ),
                _ => (
                    "Setup changed",
                    "Your edits are in Study. Solve the spot to try a decision in Practice.",
                    GOLD,
                ),
            };
            heading(ui, note, title, 17., col);
            paragraph(ui, inner.with_min_y(note.y + 16.), hint, MUTED);
            "Open Study"
        }
    };
    button(ui, button_area, message, None)
}

fn shortcuts(ui: &Ui, r: Rect, state: &State) -> Option<Page> {
    let practice = playable(state);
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
        if button(ui, bounds, name, (deck == mode).then_some(MINT)) && mode != deck {
            mode.select(ui);
        }
    }
    let links = [
        (
            Page::Practice,
            "Practice a hand",
            if !practice {
                "Solve a spot to try a decision here."
            } else if matches!(state, State::Ready(s) if s.study.stopped != Stop::Target) {
                "Try this provisional result without a grade."
            } else {
                "Try a decision from your current study."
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
            "Replay a hand history privately on this Mac.",
            CORAL,
        ),
        (
            Page::Tools,
            "More tools",
            "Explore preflop play and tournament risk.",
            rgb(185, 158, 250),
        ),
    ];
    let width = r.width() / links.len() as f32;
    let pad = (width * 0.095).min(26.);
    panel(ui, r);
    for (i, (page, name, hint, accent)) in links.into_iter().enumerate() {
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
