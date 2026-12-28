use super::*;
use crate::desktop::fields;
use lesson::{Topic, choice};

pub(super) enum Menu {
    New(Box<Setup>),
    Saved,
    Drills,
}

pub(super) enum Destination {
    Draft(Box<Setup>),
    Library { solutions: bool },
    Practice,
    Lesson(Topic),
    Omaha,
}

const NEW: &str = "New solve";
const SAVED: &str = "Open saved work";
const DRILLS: &str = "Browse drills";

pub(super) fn links(ui: &Ui, r: Rect) -> Option<Menu> {
    panel(ui, r);
    let height = r.height() / 3.;
    for (i, (name, hint)) in [
        (NEW, "Set up a hand in Study"),
        (SAVED, "Setups and solved hands"),
        (DRILLS, "Short lessons and practice"),
    ]
    .into_iter()
    .enumerate()
    {
        let row = rect(r.left(), r.top() + height * i as f32, r.width(), height);
        if i > 0 {
            ui.painter()
                .hline(r.shrink(18.).x_range(), row.top(), Stroke::new(1., LINE));
        }
        if link(ui, row, name, hint) {
            return Some(match name {
                NEW => Menu::New(Box::new(template(0))),
                SAVED => Menu::Saved,
                _ => Menu::Drills,
            });
        }
    }
    None
}

fn link(ui: &Ui, row: Rect, name: &str, hint: &str) -> bool {
    let b = hit(ui, row, name);
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}. {hint}")));
    let p = ui.painter();
    let hot = b.hovered() || b.has_focus();
    if hot {
        p.rect_filled(row.shrink(3.), 11, rgb(33, 47, 61));
    }
    if b.has_focus() {
        outline(ui, row.shrink(3.), 11, TEXT);
    }
    let at = row.left_center() + vec2(19., 0.);
    heading(ui, at - vec2(0., 11.), name, 18., TEXT);
    label(ui, at + vec2(0., 12.), hint, 14., MUTED);
    p.arrow(
        row.right_center() - vec2(40., 0.),
        vec2(18., 0.),
        Stroke::new(1.7, if hot { MINT } else { MUTED }),
    );
    b.clicked()
}

impl Home {
    pub(super) fn choose(
        &mut self,
        ui: &Ui,
        start: Option<Menu>,
        state: &State,
    ) -> Option<Destination> {
        // The background buttons are still behind the modal on its closing frame.
        if let Some(title) = self.restore.take() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
        }
        let opening = start.is_some();
        if opening {
            self.menu = start;
        }
        let menu = self.menu.as_mut()?;
        let (title, height, first) = match menu {
            Menu::New(_) => (NEW, 418., "River"),
            Menu::Saved => (SAVED, 265., "Saved spots"),
            Menu::Drills => (
                DRILLS,
                525.,
                if playable(state) {
                    "Practice a decision"
                } else {
                    "Saved solution drills"
                },
            ),
        };
        let modal = Modal::new(Id::unique(title))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(532., height));
                heading(ui, r.min + vec2(0., 15.), title, 24., TEXT);
                let body = r.with_min_y(r.top() + 46.);
                let target = match menu {
                    Menu::New(setup) => draft(
                        ui,
                        body,
                        setup,
                        matches!(state, State::Running { .. }),
                        self.opened,
                    ),
                    Menu::Saved => choices(
                        ui,
                        body,
                        [
                            (
                                "Saved spots",
                                "Opening a setup runs a new solve in Study.",
                                Destination::Library { solutions: false },
                            ),
                            (
                                "Saved solutions",
                                "Reopen a result or drill its saved line without solving.",
                                Destination::Library { solutions: true },
                            ),
                        ],
                    ),
                    Menu::Drills => drills(ui, body, state, self.opened),
                };
                if choice(
                    ui,
                    rect(r.left(), r.bottom() - 38., 110., 38.),
                    "Cancel",
                    false,
                ) {
                    ui.close();
                }
                if opening {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(first)));
                }
                target
            });
        if modal.should_close() {
            self.menu = None;
            self.restore = Some(title);
            ui.ctx().request_repaint();
            return None;
        }
        let target = modal.inner?;
        self.menu = None;
        Some(target)
    }
}

fn choices(
    ui: &Ui,
    r: Rect,
    items: impl IntoIterator<Item = (&'static str, &'static str, Destination)>,
) -> Option<Destination> {
    for (i, (name, hint, dest)) in items.into_iter().enumerate() {
        let row = rect(r.left(), r.top() + i as f32 * 70., r.width(), 64.);
        ui.painter().rect_filled(row, 11, WELL);
        if link(ui, row, name, hint) {
            return Some(dest);
        }
    }
    None
}

fn drills(ui: &Ui, r: Rect, state: &State, opened: bool) -> Option<Destination> {
    let current = if !opened {
        "Play the river example. Choose Drill to start a set."
    } else if matches!(state, State::Ready(s) if s.study.stopped != Stop::Target) {
        "This solve missed its target. Practice without a grade."
    } else {
        "Play the current decision. Choose Drill to start a set."
    };
    let practice =
        playable(state).then_some(("Practice a decision", current, Destination::Practice));
    // Reserve this row while a solve finishes so the other targets stay put.
    let r = if practice.is_none() {
        let hint = if matches!(state, State::Running { .. }) {
            "Wait for Study to finish or try a lesson below."
        } else {
            "Choose a solved decision with playable hands in Study."
        };
        heading(
            ui,
            r.min + vec2(19., 21.),
            "Practice a decision",
            18.,
            MUTED,
        );
        label(ui, r.min + vec2(19., 44.), hint, 14., MUTED);
        r.with_min_y(r.top() + 70.)
    } else {
        r
    };
    choices(
        ui,
        r,
        practice.into_iter().chain([
            (
                "Saved solution drills",
                "In Saved solutions, choose Drill here for five questions.",
                Destination::Library { solutions: true },
            ),
            (
                "Price a call",
                "River   ·   Decide how often two queens need to win.",
                Destination::Lesson(Topic::River),
            ),
            (
                "Count winning cards",
                "Turn   ·   Find the cards that beat a pair of kings.",
                Destination::Lesson(Topic::Turn),
            ),
            (
                "Find two draws",
                "Flop   ·   Count cards that make a straight or a flush.",
                Destination::Lesson(Topic::Flop),
            ),
            (
                "Try Omaha",
                "Pick the best hand using exactly two of your four cards.",
                Destination::Omaha,
            ),
        ]),
    )
}

fn template(index: usize) -> Setup {
    let mut setup = library::HOME_LESSONS[index].setup();
    setup.line.clear();
    setup
}

fn draft(ui: &mut Ui, r: Rect, setup: &mut Setup, busy: bool, opened: bool) -> Option<Destination> {
    let x = r.left();
    let y = r.top();
    label(
        ui,
        pos2(x, y + 9.),
        "Choose a starting board. Set the pot and stack in big blinds (bb).",
        15.,
        MUTED,
    );
    let cards = setup.cards().expect("fixed lesson board");
    for (i, name) in ["River", "Turn", "Flop"].into_iter().enumerate() {
        if choice(
            ui,
            rect(x + i as f32 * 180., y + 36., 172., 38.),
            name,
            cards.len() == 5 - i,
        ) && cards.len() != 5 - i
        {
            *setup = template(i);
            ui.ctx().request_discard("Change starting spot");
        }
    }
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(x + 49. * i as f32, y + 96., 43., 62.), c);
    }
    for (i, (player, range)) in [("First to act", &setup.oop), ("In position", &setup.ip)]
        .into_iter()
        .enumerate()
    {
        let at = pos2(x + 268., y + 113. + i as f32 * 30.);
        label(ui, at, player, 14., MUTED);
        heading(ui, at + vec2(104., 0.), range, 15., TEXT);
    }
    for (i, (title, value)) in [
        ("Pot (bb)", &mut setup.pot),
        ("Effective stack (bb)", &mut setup.stack),
    ]
    .into_iter()
    .enumerate()
    {
        let bounds = rect(x + 272. * i as f32, y + 210., 260., 36.);
        label(ui, bounds.min - vec2(0., 15.), title, 14., MUTED);
        fields::input(ui, bounds, title, value, false);
    }
    let valid = [&setup.pot, &setup.stack].into_iter().all(|s| {
        s.trim()
            .parse::<f32>()
            .is_ok_and(|v| v.is_finite() && v > 0.)
    });
    let (hint, color) = if !valid {
        (
            "Enter a positive number for both the pot and the effective stack.",
            CORAL,
        )
    } else if busy {
        (
            "Wait for the current solve to finish. You can cancel and return to Study.",
            GOLD,
        )
    } else if opened {
        (
            "Edit in Study replaces the current spot and unsaved edits. Choose Solve spot there when you’re ready.",
            GOLD,
        )
    } else {
        (
            "Edit the board, hands and bet sizes in Study. Choose Solve spot when you’re ready.",
            MUTED,
        )
    };
    paragraph(ui, r.with_min_y(y + 269.), hint, color);
    if valid
        && !busy
        && choice(
            ui,
            rect(r.right() - 166., r.bottom() - 38., 166., 38.),
            "Edit in Study",
            true,
        )
    {
        return Some(Destination::Draft(Box::new(setup.clone())));
    }
    None
}
