pub(super) mod cash;
#[cfg(test)]
mod cash_build;
pub(super) mod first;
mod matchups;
mod reads;
mod sets;

use super::{model::Setup, paint::*, saved::Shelf};
use eframe::egui::*;

pub struct Lesson {
    opening: Option<[&'static str; 2]>,
    pub title: &'static str,
    pub focus: &'static str,
    pub line: &'static [&'static str],
    level: &'static str,
    color: Color32,
    spot: fn() -> Setup,
}

impl Lesson {
    pub(super) fn opening(&self) -> Option<[chop_solver::cards::Card; 2]> {
        use chop_solver::cards::parse_card;
        let [a, b] = self.opening?;
        Some([parse_card(a).ok()?, parse_card(b).ok()?])
    }

    pub(super) fn setup(&self) -> Setup {
        let mut setup = (self.spot)();
        setup.line = self.line.iter().map(|s| s.to_string()).collect();
        setup
    }
}

pub(super) static CATCH: Lesson = Lesson {
    opening: None,
    title: "Catch a bluff",
    focus: "Face a pot-sized bet with queens. You beat a bluff but lose to a set. Compare calling and folding.",
    line: &["bet:10"],
    level: "Starter",
    color: GOLD,
    spot: || Setup {
        board: "Kc Td 7h 4s 2c".into(),
        oop: "KhKs,3d3s".into(),
        ip: "QQ".into(),
        pot: "10".into(),
        stack: "30".into(),
        bets: "100".into(),
        target: "0.03".into(),
        ..Setup::default()
    },
};

pub(super) static HOME_LESSONS: [&Lesson; 3] = [&CATCH, sets::DRAWS[0], sets::DRAWS[1]];

static LESSONS: [&Lesson; 4] = [
    &Lesson {
        opening: None,
        title: "Read a split",
        focus: "Act first on the river. Pick a split square and compare the EV of checking and betting.",
        line: &[],
        level: "Starter",
        color: MINT,
        spot: Setup::default,
    },
    &CATCH,
    &Lesson {
        opening: None,
        title: "Play a draw",
        focus: "The turn checks to you. Compare a heart draw with a made pair. How often does each bet?",
        line: &["check"],
        level: "Intermediate",
        color: BLUE,
        spot: || Setup {
            board: "Qh 9h 4d 2c".into(),
            oop: "AQ,KQs,99,44,JTs,87s,A5s,TT,KK,JJ,ATs,QJs".into(),
            ip: "QJs,TT,88,AJs,KQ,76s,A9s,AA,QQ,99,22,JT,AKs".into(),
            bets: "66".into(),
            ..Setup::default()
        },
    },
    &Lesson {
        opening: None,
        title: "Push or check",
        focus: "With one pot left to bet, compare a set of sevens with six-five against top pair.",
        line: &[],
        level: "Challenge",
        color: CORAL,
        spot: || Setup {
            board: "Ks 7d 2c".into(),
            oop: "7s7h,6h5h".into(),
            ip: "AhKh".into(),
            pot: "10".into(),
            stack: "10".into(),
            bets: "100".into(),
            target: "0.2".into(),
            ..Setup::default()
        },
    },
];

pub fn show(
    ui: &mut Ui,
    body: Rect,
    shelf: &mut Shelf,
    cash: &mut cash::Book,
    busy: bool,
) -> Option<(Setup, Option<&'static Lesson>)> {
    let inner = body.shrink(10.);
    let split = inner.left() + inner.width() * 0.62;
    let left = inner.with_max_x(split);
    cash.entry(ui, rect(left.right() - 412., left.top(), 132., 37.));
    let matchup = matchups::show(ui, left, busy);
    let lesson = guides(ui, left, busy);
    let saved = shelf.list(ui, inner.with_min_x(split + 22.), busy);
    lesson
        .map(|guide| (guide.setup(), Some(guide)))
        .or_else(|| matchup.or(saved).map(|setup| (setup, None)))
}

static THEMES: [(&str, &[&Lesson; 4]); 4] = [
    ("Essentials", &LESSONS),
    ("River pressure", &sets::RIVER),
    ("Draws & blockers", &sets::DRAWS),
    ("Player reads", &reads::LESSONS),
];

#[derive(Clone, Copy, Default)]
struct Place {
    theme: usize,
    focus_first: bool,
    last: [Option<usize>; THEMES.len()],
}

pub(super) fn player_reads(ui: &Ui) {
    let id = ui.make_persistent_id("guided spots");
    ui.data_mut(|d| {
        let place = d.get_temp_mut_or_default::<Place>(id);
        place.theme = THEMES.len() - 1;
        place.focus_first = true;
    });
}

fn selector(ui: &Ui, r: Rect, theme: &mut usize) {
    let width = (r.width() + 6.) / THEMES.len() as f32;
    for (index, &(name, _)) in THEMES.iter().enumerate() {
        let tab = rect(
            r.left() + index as f32 * width,
            r.top(),
            width - 6.,
            r.height(),
        );
        let response = hit(ui, tab, ("guided theme", index));
        let active = index == *theme;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, name));
        let hot = response.hovered() || response.has_focus();
        ui.painter()
            .rect_filled(tab, 8, if active { rgb(24, 57, 61) } else { PANEL });
        outline(
            ui,
            tab,
            8,
            if hot {
                MINT
            } else if active {
                rgb(49, 124, 117)
            } else {
                LINE
            },
        );
        ui.painter().text(
            tab.center(),
            Align2::CENTER_CENTER,
            name,
            bold(14.),
            if active { MINT } else { TEXT },
        );
        if response.clicked() && !active {
            *theme = index;
            ui.ctx().request_discard("Switch guided spots");
        }
    }
}

fn guides(ui: &Ui, r: Rect, busy: bool) -> Option<&'static Lesson> {
    heading(ui, r.left_top() + vec2(0., 19.), "Guided spots", 27., TEXT);
    let start = button(
        ui,
        rect(r.right() - 128., r.top(), 128., 37.),
        "Start here",
        Some(MINT),
    );
    if first::show(ui, start, busy) {
        return Some(&CATCH);
    }
    let id = ui.make_persistent_id("guided spots");
    let mut place = ui.data(|d| d.get_temp::<Place>(id)).unwrap_or_default();
    let previous = place.theme;
    selector(
        ui,
        rect(r.left(), r.top() + 47., r.width(), 34.),
        &mut place.theme,
    );
    if previous != place.theme {
        place.focus_first = false;
        ui.data_mut(|d| d.insert_temp(id, place));
    }
    let (_, lessons) = THEMES[place.theme];
    let last = place.last[place.theme];
    let grid = r.with_min_y(r.top() + 94.);
    let tile = (grid.size() - Vec2::splat(16.)) / 2.;
    for (i, &lesson) in lessons.iter().enumerate() {
        let min = grid.min + (tile + Vec2::splat(16.)) * vec2((i % 2) as f32, (i / 2) as f32);
        let outer = Rect::from_min_size(min, tile);
        let open = (!busy).then(|| hit(ui, outer, ("lesson", lesson.title)));
        let setup = (lesson.spot)();
        let board = setup.cards().expect("lesson board");
        let opening = lesson.opening();
        if i == 0
            && place.focus_first
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !ui.is_sizing_pass()
        {
            if let Some(b) = &open {
                b.request_focus();
            }
            place.focus_first = false;
            ui.data_mut(|d| d.insert_temp(id, place));
        }
        if let Some(b) = &open {
            b.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    if let Some(h) = opening {
                        format!(
                            "Open study · {} · Your hand, {}. Board, {}. {}",
                            lesson.title,
                            card_names(&h),
                            card_names(&board),
                            lesson.focus
                        )
                    } else {
                        format!("Open study · {} · {}", lesson.title, lesson.focus)
                    },
                )
            });
        }
        let hot = open.as_ref().is_some_and(|b| b.hovered() || b.has_focus());
        let color = lesson.color;
        let street = ["FLOP", "TURN", "RIVER"][board.len() - 3];
        let p = ui.painter();
        let tone = PANEL.lerp_to_gamma(color, if hot { 0.13 } else { 0.045 });
        p.rect_filled(outer, 15, tone);
        let art = p.with_clip_rect(outer.shrink(2.));
        for j in 0..6 {
            art.circle_stroke(
                outer.right_top() + vec2(24., -42.),
                87. + j as f32 * 10.,
                Stroke::new(1.2, tone.lerp_to_gamma(color, 0.12)),
            );
        }
        outline(
            ui,
            outer,
            15,
            if hot {
                color
            } else {
                tone.lerp_to_gamma(color, 0.19)
            },
        );
        if open.as_ref().is_some_and(|b| b.has_focus()) {
            outline(ui, outer.expand(2.), 16, TEXT);
        }
        let body = outer.shrink(if tile.x < 330. { 17. } else { 22. });
        let x = body.left();
        let y = body.top();
        heading(ui, pos2(x, y + 7.), street, 12., color);
        label(ui, pos2(x + 61., y + 7.), lesson.level, 14., MUTED);
        let tag = if opening.is_some() {
            pos2(body.right() - 34., body.bottom() - 8.)
        } else {
            pos2(body.right(), y + 7.)
        };
        if last == Some(i) {
            right(ui, tag, "Last opened", 13., color);
        } else if last.map(|n| n + 1) == Some(i) {
            right(ui, tag, "Try next", 13., color);
        }
        let (gap, max_width) = if opening.is_some() {
            (4., (body.width() - 5. * 4. - 20.) / 7.)
        } else {
            (7., (body.width() - 4. * 7.) / 5.)
        };
        let h = (body.height() * 0.26).clamp(48., 70.).min(max_width / 0.72);
        let w = h * 0.72;
        for j in 0..5 {
            let slot = rect(x + j as f32 * (w + gap), y + 27., w, h);
            if let Some(c) = board.get(j) {
                card(ui, slot, *c);
            } else {
                outline(ui, slot, 7, tone.lerp_to_gamma(color, 0.23));
            }
        }
        if let Some(hand) = opening {
            let start = body.right() - 2. * w - gap;
            let center = 0.5 * (start + x + 5. * w + 4. * gap);
            let line = pos2(center, y + 32.);
            p.line_segment(
                [line, line + vec2(0., h - 10.)],
                Stroke::new(1., tone.lerp_to_gamma(color, 0.35)),
            );
            right(ui, pos2(body.right(), y + 7.), "Your hand", 13., color);
            for (index, c) in hand.into_iter().enumerate() {
                card(ui, rect(start + index as f32 * (w + gap), y + 27., w, h), c);
            }
        }
        heading(ui, pos2(x, y + h + 55.), lesson.title, 22., TEXT);
        paragraph(ui, body.with_min_y(y + h + 75.), lesson.focus, MUTED);
        let bottom = body.bottom() - 8.;
        if !busy {
            heading(ui, pos2(x, bottom), "Open study", 14., color);
            p.arrow(
                pos2(body.right() - 21., bottom),
                vec2(if hot { 21. } else { 17. }, 0.),
                Stroke::new(1.8, color),
            );
        }
        if open.is_some_and(|b| b.clicked()) {
            place.last[place.theme] = Some(i);
            ui.data_mut(|d| d.insert_temp(id, place));
            return Some(lesson);
        }
    }
    None
}
