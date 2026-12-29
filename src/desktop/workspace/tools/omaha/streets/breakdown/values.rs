use super::super::super::report::decimal;
use super::*;

fn change(v: f64) -> String {
    if v != 0. && v.abs() < 0.001 {
        return if v < 0. {
            "Loss <0.001".into()
        } else {
            "Gain <0.001".into()
        };
    }
    format!("{}{}", if v > 0. { "+" } else { "" }, decimal(v, 3))
}

impl Mix {
    pub(super) fn prices(&mut self, ui: &Ui, r: Rect, side: Rect, m: &Measurement) {
        let groups = self.groups();
        let (_, title, group) = groups
            .iter()
            .find(|row| row.0 == self.chosen)
            .unwrap_or(&groups[0]);
        let name = self.group_title(title);
        let size = ui
            .painter()
            .layout_no_wrap(name.clone(), bold(22.), TEXT)
            .size()
            .x;
        heading(
            ui,
            r.min + vec2(0., 15.),
            &name,
            22. * (r.width() / size).min(1.),
            TEXT,
        );
        let prices = self
            .practice
            .as_ref()
            .and_then(|p| self.book.price(group, |i, row| p.values(i, row.cards)));
        let Some(prices) = prices else {
            let info =
                "The solver has no complete set of values for these hands. Try a different group.";
            paragraph(ui, r.with_min_y(r.top() + 60.), info, TEXT);
            readout(ui, r, "no prices", || info.into());
            return;
        };
        let unit = if m.unit == "chips" {
            "net chips"
        } else {
            "prize units"
        };
        let sub = format!(
            "{}   ·   {} of the range   ·   Values in {unit}",
            hands(group.members.len()),
            pct(group.share)
        );
        label(ui, r.min + vec2(0., 52.), &sub, 15., MUTED);
        readout(ui, r.with_max_y(r.top() + 66.), "value header", || {
            format!("{name}. {sub}.")
        });
        let x = r.left() + 11.;
        let end = |t: f32| x + t * (r.width() - 22.);
        label(ui, pos2(x, r.top() + 100.), "Move", 14., MUTED);
        for (t, title) in [
            (0.435, "Rate"),
            (0.63, "When played"),
            (0.82, "Always"),
            (1., "Change"),
        ] {
            right(ui, pos2(end(t), r.top() + 100.), title, 14., MUTED);
        }
        let n = self.moves.len();
        let old = self.action;
        if shortcut(ui, Key::ArrowDown) || shortcut(ui, Key::ArrowRight) {
            self.action = (old + 1) % n;
        }
        if shortcut(ui, Key::ArrowUp) || shortcut(ui, Key::ArrowLeft) {
            self.action = (old + n - 1) % n;
        }
        let step = ((r.height() - 229.) / n as f32).min(86.);
        for (i, (a, v)) in self.moves.iter().zip(&prices.actions).enumerate() {
            let row = rect(
                r.left(),
                r.top() + 119. + i as f32 * step,
                r.width(),
                step - 5.,
            );
            let b = hit(ui, row, ("value move", i));
            if b.clicked() {
                self.action = i;
            }
            let active = self.action == i;
            let y = row.center().y;
            let color = if active { MINT } else { TEXT };
            ui.painter()
                .rect_filled(row, 8, if active { rgb(23, 57, 61) } else { WELL });
            if b.has_focus() || b.hovered() || active {
                outline(
                    ui,
                    row,
                    8,
                    if b.has_focus() || b.hovered() {
                        TEXT
                    } else {
                        MINT
                    },
                );
            }
            let p = rate(group.actions[i].within);
            let played = v.played.map_or_else(|| "—".into(), |x| decimal(x, 3));
            let all = decimal(v.always, 3);
            let delta = change(v.change);
            heading(ui, pos2(x, y), &a.name, 15., color);
            for (t, s) in [(0.435, &p), (0.63, &played), (0.82, &all), (1., &delta)] {
                right(ui, pos2(end(t), y), s, 15., color);
            }
            b.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    b.enabled(),
                    active,
                    format!(
                        "{}. Rate {p}. When played {played}. Always {all}. Change {delta} {unit}.",
                        a.name
                    ),
                )
            });
        }
        if self.action != old {
            ui.ctx().request_discard("Choose a move to price");
        }
        let tips = [
            (
                "When played",
                "Average for hands taking this move, weighted by frequency.",
            ),
            (
                "Always",
                "Average if every hand in this group took this move.",
            ),
            (
                "Change",
                "Always minus the current mix, using unrounded values.",
            ),
        ];
        for (i, (name, text)) in tips.iter().enumerate() {
            let y = r.bottom() - 83. + 32. * i as f32;
            heading(ui, pos2(x, y), name, 14., BLUE);
            label(ui, pos2(x + 128., y), text, 14., MUTED);
            readout(
                ui,
                rect(x, y - 13., r.width() - 22., 26.),
                ("value note", i),
                || format!("{name}. {text}"),
            );
        }
        let a = &self.moves[self.action];
        let v = &prices.actions[self.action];
        let rows = [
            ("Current mix", decimal(prices.current, 3)),
            ("Always", decimal(v.always, 3)),
            ("Change", change(v.change)),
        ];
        let p = |y: f32| side.min + vec2(0., y);
        heading(ui, p(15.), &a.name, 21., TEXT);
        label(
            ui,
            p(50.),
            format!("Group average   ·   {unit}"),
            15.,
            MUTED,
        );
        for (i, (title, num)) in rows.iter().enumerate() {
            let y = 95. + i as f32 * 35.;
            let col = if i == 2 {
                if v.change < 0. { GOLD } else { MINT }
            } else {
                TEXT
            };
            heading(ui, p(y), title, 16., col);
            right(ui, pos2(side.right(), p(y).y), num, 18., col);
        }
        let selected = match (v.played, group.actions[self.action].within) {
            (None, _) => {
                "The strategy never takes this move in this group. Only the forced result is available."
            }
            (_, Some(q)) if q < 0.01 => {
                "This move is rare in this group. Its average when played can reflect just a few hands."
            }
            _ if v.change != 0. && v.change.abs() < 0.001 => {
                "This change is smaller than 0.001. Take the solve accuracy above into account."
            }
            _ if group.members.len() == 1 => {
                "There’s only one hand here. Any move it plays has the same value in both columns."
            }
            _ => {
                "The strategy can favor a move with stronger hands. Always compares moves on the same hands."
            }
        };
        let rule = "Only this decision changes. The opponent and all later decisions follow the original strategies.";
        paragraph(
            ui,
            rect(side.left(), p(204.).y, side.width(), 78.),
            selected,
            TEXT,
        );
        paragraph(
            ui,
            rect(side.left(), p(287.).y, side.width(), 78.),
            rule,
            MUTED,
        );
        readout(
            ui,
            side.with_max_y(side.bottom() - 50.),
            "value details",
            || {
                format!(
                    "{}. Group average in {unit}. Current mix {}. Always {}. Change {}. {selected} {rule}",
                    a.name, rows[0].1, rows[1].1, rows[2].1
                )
            },
        );
    }
}
