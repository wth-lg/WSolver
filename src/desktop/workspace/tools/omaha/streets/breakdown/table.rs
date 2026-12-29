use super::*;
use MadeHand::*;

pub(super) const CLASSES: [(MadeHand, &str); 10] = [
    (StraightFlush, "Straight flush"),
    (Quads, "Four of a kind"),
    (FullHouse, "Full house"),
    (Flush, "Flush"),
    (Straight, "Straight"),
    (Set, "Set"),
    (Trips, "Trips"),
    (TwoPair, "Two pair"),
    (Pair, "One pair"),
    (HighCard, "High card"),
];

fn meter(ui: &Ui, r: Rect, p: f64, color: Color32) {
    ui.painter().rect_filled(r, 4, LINE);
    if p > 0. {
        ui.painter().rect_filled(
            r.with_max_x(r.left() + (p as f32 * r.width()).clamp(1., r.width())),
            4,
            color,
        );
    }
}

impl Mix {
    fn actions(&mut self, ui: &Ui, r: Rect) {
        let old = self.action;
        if shortcut(ui, Key::ArrowLeft) {
            self.action = self.action.saturating_sub(1);
        }
        if shortcut(ui, Key::ArrowRight) {
            self.action = (self.action + 1).min(self.moves.len() - 1);
        }
        label(ui, pos2(r.left(), r.top() + 18.), "Compare", 15., MUTED);
        let width = |m: &Move| {
            ui.painter()
                .layout_no_wrap(m.name.clone(), bold(14.), TEXT)
                .size()
                .x
                + 20.
        };
        let n = self.moves.len() as f32;
        let available = (r.width() - 78.).min(n * 161.);
        let spare = (available - self.moves.iter().map(width).sum::<f32>()) / n;
        let mut x = r.left() + 78.;
        for (i, movement) in self.moves.iter().enumerate() {
            let name = &movement.name;
            let w = width(movement) + spare;
            let a = rect(x, r.top(), w - 6., 36.);
            x += w;
            let active = i == self.action;
            let b = keyed_button(ui, a, name, active.then_some(MINT), ("compare move", i));
            b.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    b.enabled(),
                    active,
                    format!("Compare {name}"),
                )
            });
            if b.clicked() {
                self.action = i;
            }
        }
        if old != self.action {
            ui.ctx().request_discard("Compare an Omaha move");
        }
    }

    pub(super) fn table(&mut self, ui: &Ui, r: Rect, side: Rect) -> Option<usize> {
        self.tabs(ui, r);
        let r = self.scope(ui, r.with_min_y(r.top() + 45.));
        self.actions(ui, r);
        let groups = self.groups();
        let i = groups.iter().position(|g| g.0 == self.chosen).unwrap_or(0);
        let mut selected = if shortcut(ui, Key::ArrowUp) {
            i.saturating_sub(1)
        } else if shortcut(ui, Key::ArrowDown) {
            (i + 1).min(groups.len() - 1)
        } else {
            i
        };
        let focus = &self.moves[self.action];
        let x = r.left();
        let y = r.top() + 63.;
        let w = r.width() - 14.;
        let count = x + w * 0.32;
        let share = x + w * 0.51;
        let play = x + w * 0.76;
        let part = x + w;
        let title = match self.tab {
            Tab::Made => "Made hand",
            Tab::Draws => "Next card",
            Tab::Blockers => "Strength",
            Tab::Inclusive => "Draw filter",
        };
        label(ui, pos2(x + 13., y), title, 14., MUTED);
        for (end, title) in [
            (count, "Hands"),
            (share, "Range"),
            (play, focus.rate.as_str()),
            (part, focus.share),
        ] {
            right(ui, pos2(end, y), title, 14., MUTED);
        }
        let height = ((r.height() - 114.) / groups.len() as f32).min(58.);
        for (idx, (_, name, g)) in groups.iter().enumerate() {
            let row = rect(x, y + 18. + height * idx as f32, r.width(), height - 3.);
            let cy = row.center().y;
            let b = hit(ui, row, ("hand group", self.tab as u8, idx));
            if b.clicked() {
                if selected != idx {
                    ui.ctx().request_discard("Inspect a group");
                }
                selected = idx;
            }
            let active = idx == selected;
            let freq = g.actions[self.action];
            let total = g.members.len();
            let a = rate(freq.within);
            let p = rate(freq.contribution);
            let color = if active { MINT } else { TEXT };
            ui.painter()
                .rect_filled(row, 7, if active { rgb(23, 57, 61) } else { WELL });
            if active || b.has_focus() || b.hovered() {
                outline(
                    ui,
                    row,
                    7,
                    if b.has_focus() || b.hovered() {
                        TEXT
                    } else {
                        MINT
                    },
                );
            }
            heading(ui, pos2(x + 13., cy), name, 15., color);
            right(ui, pos2(count, cy), total, 14., MUTED);
            right(ui, pos2(share, cy), pct(g.share), 15., color);
            meter(
                ui,
                rect(share + 18., cy - 3., play - share - 97., 6.),
                freq.within.unwrap_or(0.),
                MINT,
            );
            right(ui, pos2(play, cy), &a, 15., color);
            right(ui, pos2(part, cy), &p, 15., color);
            b.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    b.enabled(),
                    active,
                    format!(
                        "{name}. {}, {} of range. {} {a}. {} {p}.",
                        hands(total),
                        pct(g.share),
                        focus.rate,
                        focus.share
                    ),
                )
            });
        }
        let note = if self.tab == Tab::Inclusive {
            "These rows overlap. A hand can match more than one filter."
        } else if self.filters.active() {
            "Range and move shares still use the full decision."
        } else {
            "Select a group   ·   Up / Down     Change move   ·   Left / Right"
        };
        readout(ui, r.with_min_y(r.bottom() - 25.), "groups caption", || {
            note.into()
        });
        label(ui, pos2(x, r.bottom() - 10.), note, 14., MUTED);
        let (kind, name, group) = &groups[selected];
        if self.chosen != *kind && self.hand.is_some() {
            self.hand = Some(0);
        }
        self.chosen = *kind;
        if self.hand.is_some() {
            return self.hand(ui, side, name, group);
        }
        if self.practice.is_some() {
            let open = button_response(
                ui,
                rect(side.right() - 87., side.top() - 2., 87., 30.),
                "Move EV",
                None,
            );
            open.widget_info(|| WidgetInfo::labeled(Role::Button, open.enabled(), "Move EV"));
            if open.clicked() || shortcut(ui, Key::V) {
                self.sheet = Some(Sheet::Values);
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to mix")));
                ui.ctx().request_discard("Price this group");
                return None;
            }
            open.on_hover_text("V · Compare the expected value of each move for this group.");
        }
        self.detail(ui, side, name, group);
        let view = rect(side.left(), side.bottom() - 42., side.width(), 42.);
        let view = if let Some(practice) = self.practice.as_mut() {
            let start = button_response(ui, view, "Practice group", Some(MINT));
            start.widget_info(|| {
                WidgetInfo::labeled(Role::Button, start.enabled(), "Practice group")
            });
            if (start.clicked() || shortcut(ui, Key::T)) && !super::super::practice::repeated(ui) {
                practice.start_group(ui, &group.members);
                ui.ctx().request_discard("Draw from this hand group");
                return None;
            }
            start.on_hover_text(
                "T · Practice just these hands. More frequent hands appear more often.",
            );
            view.translate(vec2(0., -49.))
        } else {
            view
        };
        let view = self.keep(
            ui,
            view,
            *kind,
            name,
            group.members.len() < groups[0].2.members.len(),
        );
        if button(
            ui,
            view,
            "Show hands",
            if self.practice.is_some() {
                None
            } else {
                Some(MINT)
            },
        ) || shortcut(ui, Key::H)
        {
            self.hand = Some(0);
            ui.ctx().request_discard("Browse a group of hands");
        }
        None
    }

    fn detail(&self, ui: &Ui, r: Rect, name: &str, g: &Group) {
        let p = |dy: f32| r.min + vec2(0., dy);
        let x = r.left();
        let w = r.width();
        let focus = &self.moves[self.action];
        let verb = &focus.verb;
        heading(ui, p(12.), name, 22., TEXT);
        let share = format!(
            "{} of {}    ·    {} of the range",
            g.members.len(),
            hands(self.book.rows().len()),
            pct(g.share)
        );
        label(ui, p(43.), &share, 14., MUTED);
        let freq = g.actions[self.action];
        for (i, (value, heading_text, details, color)) in [
            (
                freq.within,
                focus.rate.as_str(),
                format!("How often do you {verb} with hands in this group?"),
                MINT,
            ),
            (
                freq.contribution,
                focus.share,
                if freq.contribution.is_some() {
                    format!("When you {verb}, how often do you have a hand in this group?")
                } else {
                    "The strategy never takes this move here.".into()
                },
                BLUE,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 61. + i as f32 * 92.;
            heading(ui, p(y + 10.), heading_text, 16., TEXT);
            right(ui, pos2(r.right(), p(y + 10.).y), rate(value), 20., color);
            meter(ui, rect(x, p(y + 35.).y, w, 8.), value.unwrap_or(0.), color);
            paragraph(ui, rect(x, p(y + 49.).y, w, 43.), &details, MUTED);
            readout(ui, rect(x, p(y).y, w, 92.), ("explain", i), || {
                format!("{name}. {share}. {heading_text} {}. {details}", rate(value))
            });
        }
        let note = self.hint();
        let bottom = if self.practice.is_some() {
            r.bottom() - 99.
        } else {
            r.bottom() - 47.
        };
        let area = r
            .with_min_y((bottom - 72.).max(p(248.).y))
            .with_max_y(bottom);
        paragraph(ui, area, note, MUTED);
        readout(ui, area, "conditional", || note.into());
    }
}
