use super::*;
use crate::desktop::fields;
use lesson::{Topic, choice};
use library::cash::Book;

pub(super) enum Menu {
    New(Box<Setup>),
    Drills,
}

pub(super) enum Link {
    New,
    Saved,
    #[cfg(target_os = "macos")]
    Progress,
    Drills,
}

pub(super) enum Destination {
    Draft(Box<Setup>),
    Saved,
    #[cfg(target_os = "macos")]
    Progress,
    Practice,
    Five,
    Lesson(Topic),
    Omaha,
}

const NEW: &str = "New solve";
const SAVED: &str = "Saved solutions";
const DRILLS: &str = "Browse drills";

pub(super) fn links(
    ui: &Ui,
    r: Rect,
    cash: &mut Book,
    #[cfg(target_os = "macos")] live: bool,
) -> Option<Link> {
    panel(ui, r);
    let items = [
        (NEW, "Build a hand in Study", Link::New),
        (SAVED, "Reopen a result or practice a line", Link::Saved),
        #[cfg(target_os = "macos")]
        if live {
            ("Live study", "Return to your open solve", Link::Progress)
        } else {
            (
                "Saved progress",
                "Resume from a saved round",
                Link::Progress,
            )
        },
        (DRILLS, "Pick a lesson or a practice set", Link::Drills),
    ];
    let height = r.height() / (items.len() + 1) as f32;
    let edge = |i: usize| r.top() + height * i as f32;
    let first = r.with_max_y(edge(1));
    cash.handle_entry(link(ui, first, Book::ENTRY, "Heads-up & six-handed starts"));
    for (i, (name, hint, destination)) in items.into_iter().enumerate() {
        let row = r.with_min_y(edge(i + 1)).with_max_y(edge(i + 2));
        ui.painter()
            .hline(r.shrink(18.).x_range(), row.top(), Stroke::new(1., LINE));
        if link(ui, row, name, hint).clicked() {
            return Some(destination);
        }
    }
    None
}

fn link(ui: &Ui, row: Rect, name: &str, hint: &str) -> Response {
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
    let compact = row.height() < 54.;
    let (dy, title, detail) = if compact {
        (9., 16., 13.)
    } else {
        (11., 18., if row.width() < 400. { 14. } else { 15. })
    };
    if row.height() < 43. {
        heading(ui, at, name, 15., TEXT);
        b.clone().on_hover_text(hint);
    } else {
        heading(ui, at - vec2(0., dy), name, title, TEXT);
        label(ui, at + vec2(0., dy + 1.), hint, detail, MUTED);
    }
    p.arrow(
        row.right_center() - vec2(40., 0.),
        vec2(18., 0.),
        Stroke::new(1.7, if hot { MINT } else { MUTED }),
    );
    b
}

impl Home {
    pub(super) fn choose(
        &mut self,
        ui: &Ui,
        start: Option<Link>,
        state: &State,
    ) -> Option<Destination> {
        // The background buttons are still behind the modal on its closing frame.
        if let Some(title) = self.restore.take() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
        }
        let opening = start.is_some();
        if let Some(link) = start {
            self.menu = Some(match link {
                Link::New => Menu::New(Box::new(template(0))),
                Link::Saved => return Some(Destination::Saved),
                #[cfg(target_os = "macos")]
                Link::Progress => return Some(Destination::Progress),
                Link::Drills => Menu::Drills,
            });
        }
        let menu = self.menu.as_mut()?;
        let (title, height, first) = match menu {
            Menu::New(_) => (NEW, 418., "River"),
            Menu::Drills => (
                DRILLS,
                563.,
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
    ready: bool,
    items: impl IntoIterator<Item = (&'static str, &'static str, Destination)>,
) -> Option<Destination> {
    for (i, (name, hint, dest)) in items.into_iter().enumerate() {
        let row = rect(r.left(), r.top() + i as f32 * 66., r.width(), 60.);
        ui.painter().rect_filled(row, 11, WELL);
        if !ready && matches!(dest, Destination::Practice | Destination::Five) {
            heading(ui, row.min + vec2(19., 18.), name, 18., MUTED);
            label(ui, row.min + vec2(19., 42.), hint, 14., MUTED);
            readout(ui, row, name, || format!("{name}. {hint}"));
        } else if link(ui, row, name, hint).clicked() {
            return Some(dest);
        }
    }
    None
}

fn drills(ui: &Ui, r: Rect, state: &State, opened: bool) -> Option<Destination> {
    let provisional = matches!(state, State::Ready(s) if !on_target(s));
    let current = if provisional {
        "This solve missed its target. Practice without a grade."
    } else if opened {
        "Draw a fresh hand at the current Study decision."
    } else {
        "Draw a fresh hand from the river example."
    };
    let enabled = playable(state);
    let quick = if provisional {
        "This solve missed its target. Try five ungraded hands."
    } else if opened {
        "Mix decisions from this street in Study, then review your moves."
    } else {
        "Try the river example, then see which hands to practise again."
    };
    let wait = if matches!(state, State::Running { .. }) {
        "Wait for Study to finish or try a lesson below."
    } else {
        "Choose a solved decision with playable hands in Study."
    };
    choices(
        ui,
        r,
        enabled,
        [
            (
                "Practice a decision",
                if enabled { current } else { wait },
                Destination::Practice,
            ),
            (
                "Five quick hands",
                if enabled {
                    quick
                } else {
                    "Open a solved spot to start a five-question set."
                },
                Destination::Five,
            ),
            (
                "Saved solution drills",
                "In Saved solutions, choose Drill here for five questions.",
                Destination::Saved,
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
        ],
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
