//! Both views use the same report. Keep card identities across sorts and reruns.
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
    ) {
        let p = r.min;
        heading(ui, p + vec2(0., 96.), "OOP equity vs average", 17., TEXT);
        label(ui, p + vec2(196., 96.), "in percentage points", 14., MUTED);
        heading(ui, p + vec2(354., 96.), "+ helps OOP", 14., MINT);
        heading(ui, p + vec2(470., 96.), "− helps IP", 14., GOLD);
        sort.controls(ui, p + vec2(618., 80.), &mut report.rows);

        let mut cells = [None; 52];
        for (i, row) in report.rows.iter().enumerate() {
            let c = usize::from(row.card);
            let slot = if *sort == Sort::Deck {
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
                if *sort == Sort::Deck {
                    outline(ui, tile, 6, LINE);
                    ui.painter()
                        .text(tile.center(), Align2::CENTER_CENTER, "×", bold(16.), MUTED);
                }
                continue;
            };
            let pick = hit(ui, tile, ("shift", row.card));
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
            pick.on_hover_text_at_pointer(format!(
                "{} · {} chance\nOOP {}    IP {}\n{}",
                name,
                results::chance(row),
                equity(row, 0),
                equity(row, 1),
                status(&row.status).0
            ));
        }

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
        let total = report.rows.len();
        heading(
            ui,
            area + vec2(0., 111.),
            format!("{total} legal cards"),
            16.,
            TEXT,
        );
        let mass = results::coverage(
            report.equity.as_ref().map_or(0., |v| v.coverage),
            report.rows.iter().all(|r| r.showdown.is_some()),
        );
        label(
            ui,
            area + vec2(0., 138.),
            format!("Equity covers {mass} of deals"),
            14.,
            MUTED,
        );
        compare(ui, area + vec2(244., 0.), report, current, pin);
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
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("shift", row.card))));
            break;
        }
    }
}

fn signed(value: f64, digits: usize) -> String {
    if value == 0. {
        "0".into()
    } else if value.abs() < 10f64.powi(-(digits as i32)) {
        let sign = if value < 0. { "−" } else { "+" };
        format!("{sign}<{:.digits$}", 10f64.powi(-(digits as i32)))
    } else {
        format!("{value:+.digits$}")
    }
}

fn equity(row: &Row, seat: usize) -> String {
    row.showdown
        .as_ref()
        .map_or_else(|| "—".into(), |s| format!("{:.2}%", 100. * s.equity[seat]))
}

fn compare(ui: &Ui, p: Pos2, report: &Report, current: &Row, pin: Option<&Row>) {
    ui.painter()
        .rect_filled(Rect::from_min_size(p, vec2(672., 192.)), 10, WELL);
    let at = |x, y| p + vec2(x, y);
    for (i, (name, row)) in [("Selected", Some(current)), ("Pinned", pin)]
        .into_iter()
        .enumerate()
    {
        let x = 168. + 170. * i as f32;
        if let Some(row) = row {
            let color = if i == 0 { TEXT } else { BLUE };
            card(ui, rect(p.x + x, p.y + 9., 23., 30.), row.card);
            heading(
                ui,
                at(x + 32., 24.),
                format!("{name} {}", card_name(row.card)),
                16.,
                color,
            );
            let (state, ink) = status(&row.status);
            label(
                ui,
                at(x, 57.),
                format!("{} chance", results::chance(row)),
                14.,
                TEXT,
            );
            label(ui, at(x, 171.), state, 14., ink);
        } else {
            heading(ui, at(x, 24.), "Weighted mean", 16., TEXT);
            label(ui, at(x, 57.), "By deal chance", 14., MUTED);
        }
    }
    heading(
        ui,
        at(508., 24.),
        if pin.is_some() { "vs pin" } else { "vs mean" },
        16.,
        TEXT,
    );
    label(ui, at(16., 57.), "Next card", 14., MUTED);
    for (seat, (name, color)) in [("OOP", MINT), ("IP", GOLD)].into_iter().enumerate() {
        let y = 87. + 30. * seat as f32;
        heading(ui, at(16., y), format!("{name} equity"), 15., color);
        heading(ui, at(168., y), equity(current, seat), 16., color);
        let base = match pin {
            Some(row) => row.showdown.as_ref().map(|s| s.equity[seat]),
            None => report.equity.as_ref().map(|a| a.mean[seat]),
        };
        if let Some(b) = base {
            heading(ui, at(338., y), format!("{:.2}%", b * 100.), 16., color);
            if let Some(s) = &current.showdown {
                let diff = signed((s.equity[seat] - b) * 100., 2);
                label(ui, at(508., y), format!("{diff} pp"), 15., TEXT);
            }
        } else {
            label(ui, at(338., y), "—", 15., MUTED);
        }
    }
}
