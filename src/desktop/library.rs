pub(super) mod first;

use super::{model::Setup, paint::*, saved::Shelf};
use eframe::egui::*;

pub struct Lesson {
    pub title: &'static str,
    pub focus: &'static str,
    pub line: &'static [&'static str],
    level: &'static str,
    color: Color32,
    spot: fn() -> Setup,
}

impl Lesson {
    pub(super) fn setup(&self) -> Setup {
        let mut setup = (self.spot)();
        setup.line = self.line.iter().map(|s| s.to_string()).collect();
        setup
    }
}

pub(super) static CATCH: Lesson = Lesson {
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

static LESSONS: [&Lesson; 4] = [
    &Lesson {
        title: "Read a split",
        focus: "Act first on the river. Pick a split square and compare the EV of checking and betting.",
        line: &[],
        level: "Starter",
        color: MINT,
        spot: Setup::default,
    },
    &CATCH,
    &Lesson {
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
    busy: bool,
) -> Option<(Setup, Option<&'static Lesson>)> {
    let inner = body.shrink(10.);
    let split = inner.left() + inner.width() * 0.62;
    let lesson = guides(ui, inner.with_max_x(split), busy);
    let saved = shelf.list(ui, inner.with_min_x(split + 22.), busy);
    lesson
        .map(|guide| (guide.setup(), Some(guide)))
        .or_else(|| saved.map(|setup| (setup, None)))
}

fn guides(ui: &Ui, r: Rect, busy: bool) -> Option<&'static Lesson> {
    heading(ui, r.left_top() + vec2(0., 19.), "Guided spots", 27., TEXT);
    label(
        ui,
        r.left_top() + vec2(0., 52.),
        if busy {
            "A solve is running. You can still try the first lesson."
        } else {
            "Learn to price a call or open any spot to solve it on this Mac."
        },
        15.,
        MUTED,
    );
    let start = button(
        ui,
        rect(r.right() - 128., r.top() + 9., 128., 42.),
        "Start here",
        Some(MINT),
    );
    if first::show(ui, start, busy) {
        return Some(&CATCH);
    }
    let grid = r.with_min_y(r.top() + 84.);
    let tile = (grid.size() - Vec2::splat(16.)) / 2.;
    for (i, &lesson) in LESSONS.iter().enumerate() {
        let min = grid.min + (tile + Vec2::splat(16.)) * vec2((i % 2) as f32, (i / 2) as f32);
        let outer = Rect::from_min_size(min, tile);
        let open = (!busy).then(|| hit(ui, outer, ("lesson", i)));
        let hot = open.as_ref().is_some_and(|b| b.hovered() || b.has_focus());
        let color = lesson.color;
        let setup = (lesson.spot)();
        let board = setup.cards().expect("lesson board");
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
        let body = outer.shrink(if tile.x < 330. { 17. } else { 22. });
        let x = body.left();
        let y = body.top();
        heading(ui, pos2(x, y + 7.), street, 12., color);
        label(ui, pos2(x + 61., y + 7.), lesson.level, 14., MUTED);
        let h = (body.height() * 0.26).clamp(48., 70.);
        for j in 0..5 {
            let slot = rect(x + j as f32 * (h * 0.72 + 7.), y + 32., h * 0.72, h);
            if let Some(c) = board.get(j) {
                card(ui, slot, *c);
            } else {
                outline(ui, slot, 7, tone.lerp_to_gamma(color, 0.23));
            }
        }
        heading(ui, pos2(x, y + h + 60.), lesson.title, 22., TEXT);
        paragraph(ui, body.with_min_y(y + h + 80.), lesson.focus, MUTED);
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
            return Some(lesson);
        }
    }
    None
}
