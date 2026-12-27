//! Both views use the same report. Keep card identities across sorts and reruns.
mod detail;
use super::*;

#[derive(Default, Clone, Copy)]
pub(super) struct Comparison {
    pub open: bool,
    pinned: Option<Card>,
}

impl Comparison {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        report: &mut Report,
        selected: &mut Option<Card>,
        sort: &mut Sort,
        mode: Mode,
    ) {
        let p = r.min;
        heading(ui, p + vec2(0., 96.), "OOP equity vs average", 17., TEXT);
        label(
            ui,
            p + vec2(196., 96.),
            "in percentage points (pp)",
            14.,
            MUTED,
        );
        heading(ui, p + vec2(373., 96.), "+ helps OOP", 14., MINT);
        heading(ui, p + vec2(485., 96.), "− helps IP", 14., GOLD);
        sort.controls(ui, p + vec2(618., 80.), &mut report.rows);

        self.grid(ui, p, report, selected, *sort);
        let find = |c| report.rows.iter().find(|row| Some(row.card) == c);
        let Some(current) = find(*selected) else {
            return;
        };
        let area = p + vec2(0., 319.);
        if button(ui, rect(area.x, area.y, 108., 33.), "Pin card", None)
            || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::P))
        {
            self.pinned = Some(current.card);
        }
        if self.pinned.is_some()
            && button(
                ui,
                rect(area.x + 116., area.y, 112., 33.),
                "Clear pin",
                None,
            )
        {
            self.pinned = None;
        }
        label(
            ui,
            area + vec2(0., 54.),
            "Arrows select · P pins a card",
            14.,
            TEXT,
        );
        let pin = find(self.pinned);
        let hint = if pin.is_some() {
            "Pick another card to compare."
        } else {
            "Pin one to compare two cards."
        };
        label(ui, area + vec2(0., 76.), hint, 14., MUTED);
        detail::show(ui, area, report, current, pin, mode);
    }

    fn grid(&self, ui: &Ui, p: Pos2, report: &Report, selected: &mut Option<Card>, sort: Sort) {
        let mut cells = [None; 52];
        for (i, row) in report.rows.iter().enumerate() {
            let c = usize::from(row.card);
            let slot = if sort == Sort::Deck {
                (3 - c % 4) * 13 + 12 - c / 4
            } else {
                i
            };
            cells[slot] = Some(row);
        }
        navigate(ui, &cells, selected);
        let shift = |row: &Row| -> Option<f64> {
            Some(100. * (row.showdown.as_ref()?.equity[0] - report.equity.as_ref()?.mean[0]))
        };
        let peak = report
            .rows
            .iter()
            .filter_map(shift)
            .map(f64::abs)
            .fold(0.1, f64::max);
        for (i, cell) in cells.iter().enumerate() {
            let x = p.x + (i % 13) as f32 * 71.;
            let y = p.y + 122. + (i / 13) as f32 * 47.;
            let tile = rect(x, y, 64., 41.);
            let Some(row) = cell else {
                if sort == Sort::Deck {
                    outline(ui, tile, 6, LINE);
                    let c = 51 - (i % 13) * 4 - i / 13;
                    ui.interact(tile, ui.make_persistent_id(("blocked", c)), Sense::hover())
                        .on_hover_text(format!(
                            "{} is on the board or blocked by the ranges.",
                            card_name(c as Card)
                        ));
                    ui.painter()
                        .text(tile.center(), Align2::CENTER_CENTER, "×", bold(16.), MUTED);
                }
                continue;
            };
            // One Tab stop for the deck. Arrow keys move that stop with the selection.
            let id = ui.make_persistent_id(("shift", row.card));
            let sense = if *selected == Some(row.card) {
                Sense::click()
            } else {
                Sense::CLICK
            };
            let pick = ui
                .interact(tile, id, sense)
                .on_hover_cursor(CursorIcon::PointingHand);
            if pick.clicked() {
                *selected = Some(row.card);
            }
            let active = *selected == Some(row.card);
            let pin = self.pinned == Some(row.card);
            let change = shift(row);
            let shade = change.map_or(WELL, |delta| {
                let end = if delta > 0. {
                    rgb(26, 111, 98)
                } else {
                    rgb(141, 83, 33)
                };
                rgb(37, 47, 64).lerp_to_gamma(end, (delta.abs() / peak) as f32)
            });
            ui.painter().rect_filled(tile, 6, shade);
            card(ui, rect(x + 4., y + 6., 21., 28.), row.card);
            let value = change.map_or_else(|| "—".into(), |d| signed(d, 1));
            ui.painter().text(
                pos2(x + 44., y + 20.),
                Align2::CENTER_CENTER,
                &value,
                fit(ui, &value, 13., 37.),
                TEXT,
            );
            if active || pin || pick.hovered() || pick.has_focus() {
                let col = if active {
                    TEXT
                } else if pin {
                    BLUE
                } else {
                    MUTED
                };
                outline(ui, tile.expand(2.), 8, col);
                if active || pin {
                    outline(ui, tile.expand(1.), 7, col);
                }
            }
            let name = card_name(row.card);
            pick.widget_info(|| WidgetInfo::selected(Role::Button, true, active, &name));
            pick.on_hover_ui_at_pointer(|ui| detail::tooltip(ui, row));
        }
    }
}

fn navigate(ui: &Ui, cells: &[Option<&Row>; 52], selected: &mut Option<Card>) {
    let step = ui.input_mut(|i| {
        [
            (Key::ArrowRight, 1),
            (Key::ArrowLeft, -1),
            (Key::ArrowUp, -13),
            (Key::ArrowDown, 13),
        ]
        .into_iter()
        .find(|(key, _)| i.consume_key(Modifiers::NONE, *key))
    });
    let Some((_, step)) = step else { return };
    let Some(index) = cells
        .iter()
        .position(|c| c.is_some_and(|r| Some(r.card) == *selected))
    else {
        return;
    };
    for n in 1..=52 {
        let next = (index as i32 + n * step).rem_euclid(52) as usize;
        if let Some(row) = cells[next] {
            *selected = Some(row.card);
            let id = ui.make_persistent_id(("shift", row.card));
            ui.memory_mut(|m| {
                m.move_focus(FocusDirection::None);
                m.request_focus(id);
            });
            break;
        }
    }
}

fn signed(value: f64, digits: usize) -> String {
    let unit = 10f64.powi(-(digits as i32));
    if value == 0. {
        "0".into()
    } else if value.abs() < unit {
        let sign = if value < 0. { "−" } else { "+" };
        format!("{sign}<{unit:.digits$}")
    } else {
        format!("{value:+.digits$}")
    }
}
