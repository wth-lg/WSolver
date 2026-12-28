//! Small, editable cash examples. Only Solve in Study creates a setup.
use super::*;
use chop_solver::cards::parse_card;

struct Game {
    title: &'static str,
    action: &'static str,
    seats: [&'static str; 2], // Out of position, then in position.
    ranges: [&'static str; 2],
    paid: f32,
    folded: f32,
}

const GAMES: [Game; 3] = [
    Game {
        title: "Button vs big blind",
        action: "Button opens to 2.5. Small blind folds. Big blind calls 1.5 more.",
        seats: ["Big blind", "Button"],
        ranges: ["A5s, Q9s, 87s, 55:0.5", "AQs, 88, JTs, K9s:0.5"],
        paid: 2.5,
        folded: 0.5,
    },
    Game {
        title: "Small blind 3-bet",
        action: "Button opens to 2.5. Small blind raises to 9. Big blind folds. Button calls 6.5 more.",
        seats: ["Small blind", "Button"],
        ranges: ["QQ, AKs, KQs, 76s:0.5", "99, AQs, AKs, TT:0.5"],
        paid: 9.,
        folded: 1.,
    },
    Game {
        title: "Blind vs blind",
        action: "Everyone folds to the small blind, who adds 0.5 to call. Big blind checks.",
        seats: ["Small blind", "Big blind"],
        ranges: ["J9s, T7s, 63s, 55:0.5", "A4s, J8s, 95s, K3s:0.5"],
        paid: 1.,
        folded: 0.,
    },
];

const FLOPS: [(&str, [&str; 3]); 3] = [
    ("Ace high", ["Ac", "7d", "2s"]),
    ("Connected", ["Jh", "Th", "8c"]),
    ("Paired", ["9s", "9d", "4c"]),
];

#[derive(Clone, Copy, Default)]
struct Picker {
    open: bool,
    game: usize,
    flop: usize,
    checked: bool,
}

impl Game {
    fn pot(&self) -> f32 {
        2. * self.paid + self.folded
    }

    fn stack(&self) -> f32 {
        40. - self.paid
    }
}

impl Picker {
    fn setup(self) -> Setup {
        let game = &GAMES[self.game];
        Setup {
            board: FLOPS[self.flop].1.join(" "),
            oop: game.ranges[0].into(),
            ip: game.ranges[1].into(),
            pot: game.pot().to_string(),
            stack: game.stack().to_string(),
            bets: "50".into(),
            target: "0.2".into(),
            line: if self.checked {
                vec!["check".into()]
            } else {
                Vec::new()
            },
            ..Setup::default()
        }
    }
}

pub(super) fn show(ui: &Ui, r: Rect, busy: bool) -> Option<Setup> {
    let id = ui.make_persistent_id("cash matchups");
    let mut picker = ui.data(|d| d.get_temp::<Picker>(id)).unwrap_or_default();
    let entry = rect(r.right() - 272., r.top(), 132., 37.);
    if busy {
        right(ui, entry.right_center(), "Solve in progress", 14., GOLD);
    } else {
        let edit = button_response(ui, entry, "Matchups", None);
        edit.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, "Matchups · editable cash examples")
        });
        picker.open |= edit
            .on_hover_text("Choose a matchup to edit and solve.")
            .clicked();
    }
    if !picker.open {
        return None;
    }

    let modal = Modal::new(id)
        .frame(Frame::new().fill(PANEL).inner_margin(26).corner_radius(16))
        .backdrop_color(Color32::from_black_alpha(190))
        .show(ui.ctx(), |ui| picker.content(ui, busy));
    let close = modal.should_close();
    picker.open = !modal.inner && !close;
    ui.data_mut(|d| d.insert_temp(id, picker));
    (modal.inner && !close).then(|| picker.setup())
}

fn tile(ui: &Ui, bounds: Rect, title: &str, selected: bool) -> bool {
    let b = hit(ui, bounds, title);
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, title));
    let hot = b.hovered() || b.has_focus();
    ui.painter()
        .rect_filled(bounds, 10, if selected { rgb(24, 57, 61) } else { WELL });
    outline(
        ui,
        bounds,
        10,
        if hot {
            TEXT
        } else if selected {
            MINT
        } else {
            LINE
        },
    );
    if selected {
        ui.painter()
            .circle_filled(bounds.right_top() + vec2(-13., 14.), 4., MINT);
    }
    b.clicked()
}

impl Picker {
    fn content(&mut self, ui: &mut Ui, busy: bool) -> bool {
        let (_, r) = ui.allocate_space(vec2(876., 510.));
        let at = |x, y| r.left_top() + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 18.), "Choose a matchup", 25., TEXT);
        label(
            ui,
            at(258., 18.),
            "Hold’em cash   ·   40 bb each   ·   Blinds 0.5 / 1 bb   ·   No rake",
            15.,
            MUTED,
        );
        if button(ui, area(790., 0., 86., 36.), "Close", None) {
            ui.close();
        }

        self.preflop(ui, at(0., 67.));
        self.flop_and_decision(ui, at(406., 67.));

        ui.painter()
            .hline(r.x_range(), at(0., 449.).y, Stroke::new(1., LINE));
        heading(
            ui,
            at(0., 475.),
            "Check or bet half the pot, capped at all-in. Facing a bet, fold or call.",
            15.,
            TEXT,
        );
        label(
            ui,
            at(0., 500.),
            "You can edit the ranges in Study. Choose Save spot to keep this setup.",
            14.,
            MUTED,
        );
        !busy
            && button(
                ui,
                area(690., 466., 186., 44.),
                "Solve in Study",
                Some(MINT),
            )
    }

    fn preflop(&mut self, ui: &Ui, origin: Pos2) {
        let at = |x, y| origin + vec2(x, y);
        heading(ui, origin, "Preflop action", 18., TEXT);
        for (i, game) in GAMES.iter().enumerate() {
            let row = Rect::from_min_size(at(0., 22. + 92. * i as f32), vec2(378., 84.));
            if tile(ui, row, game.title, self.game == i) {
                self.game = i;
            }
            heading(ui, row.min + vec2(16., 21.), game.title, 16., TEXT);
            paragraph(
                ui,
                row.shrink(16.)
                    .with_min_y(row.top() + 37.)
                    .with_max_y(row.bottom() - 5.),
                game.action,
                MUTED,
            );
        }
        let game = &GAMES[self.game];
        let paid = game.paid;
        let dead = if game.folded > 0. {
            format!(" + {}", game.folded)
        } else {
            String::new()
        };
        label(ui, at(0., 323.), "Flop pot", 15., MUTED);
        heading(
            ui,
            at(118., 323.),
            format!("{paid} + {paid}{dead} = {} bb", game.pot()),
            17.,
            MINT,
        );
        label(ui, at(0., 355.), "Stack left", 15., MUTED);
        heading(
            ui,
            at(118., 355.),
            format!("40 − {paid} = {} bb", game.stack()),
            17.,
            TEXT,
        );
    }

    fn flop_and_decision(&mut self, ui: &Ui, origin: Pos2) {
        let at = |x, y| origin + vec2(x, y);
        let game = &GAMES[self.game];
        heading(ui, origin, "Flop", 18., TEXT);
        for (i, (name, cards)) in FLOPS.iter().enumerate() {
            let row = Rect::from_min_size(at(160. * i as f32, 22.), vec2(150., 111.));
            if tile(ui, row, name, self.flop == i) {
                self.flop = i;
            }
            for (j, c) in cards.iter().enumerate() {
                let p = row.min + vec2(13. + 43. * j as f32, 19.);
                card(
                    ui,
                    rect(p.x, p.y, 37., 52.),
                    parse_card(c).expect("matchup card"),
                );
            }
            ui.painter().text(
                row.center_bottom() - vec2(0., 20.),
                Align2::CENTER_CENTER,
                name,
                bold(15.),
                TEXT,
            );
        }
        heading(ui, at(0., 162.), "Choose your decision", 18., TEXT);
        let [oop, ip] = game.seats;
        for (i, name) in [format!("{oop} first"), format!("{ip} after a check")]
            .iter()
            .enumerate()
        {
            let row = Rect::from_min_size(at(240. * i as f32, 184.), vec2(230., 43.));
            if tile(ui, row, name, self.checked == (i == 1)) {
                self.checked = i == 1;
            }
            ui.painter()
                .text(row.center(), Align2::CENTER_CENTER, name, bold(15.), TEXT);
        }
        heading(ui, at(0., 257.), "Example ranges", 18., TEXT);
        right(ui, at(470., 257.), "No preflop solve", 14., MUTED);
        for (i, seat) in game.seats.iter().enumerate() {
            let y = 288. + 27. * i as f32;
            label(ui, at(0., y), seat, 15., MUTED);
            heading(ui, at(129., y), game.ranges[i], 16., TEXT);
        }
        label(
            ui,
            at(0., 349.),
            "s = suited   ·   :0.5 = half weight   ·   Board cards excluded",
            14.,
            MUTED,
        );
    }
}
