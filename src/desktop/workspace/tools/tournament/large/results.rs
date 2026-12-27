use super::*;

// Use the same precision for gains and losses. Never show a signed zero.
fn amount(v: f64) -> String {
    format!("{v:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn delta(d: f64) -> String {
    if d == 0. {
        return "0".into();
    }
    if d.abs() < 0.00005 {
        return "≈0".into();
    }
    let sign = if d > 0. { "+" } else { "" };
    format!("{sign}{}", amount(d))
}

fn chance(p: f64) -> String {
    if p > 0. && p < 0.0000005 {
        return "<0.0001%".into();
    }
    if p > 0.9999995 {
        return ">99.9999%".into();
    }
    format!("{:.4}%", p * 100.)
}

impl Results {
    pub(super) fn show(&self, ui: &mut Ui, r: Rect, seat: &mut String) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let rows = &self.before.players;
        let n = rows.len();
        let paid = self.prizes.partition_point(|&v| v > 0.);
        let total = self.prizes.iter().map(|p| (100. * p).round()).sum::<f64>() / 100.;
        label(
            ui,
            pos2(x, y),
            format!("{n} seats   ·   {paid} paid   ·   {total:.2} prize pool"),
            15.,
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), y),
            "Zero or omitted = unpaid.",
            14.,
            MUTED,
        );
        self.effects(ui, r, seat);
        let cy = y + 108.;
        heading(ui, pos2(x, cy), "Find seat", 16., TEXT);
        let _ = entry(
            ui,
            rect(x + 88., cy - 16., 70., 32.),
            "Field seat",
            seat,
            false,
        );
        let selected = index(seat, n);
        for (j, name) in ["Prev", "Next"].into_iter().enumerate() {
            if button(
                ui,
                rect(x + 166. + j as f32 * 64., cy - 16., 58., 32.),
                name,
                None,
            ) {
                let i = selected.unwrap_or_default();
                *seat = (1 + if j == 0 { (i + n - 1) % n } else { (i + 1) % n }).to_string();
                ui.ctx().request_repaint();
            }
        }
        let Some(i) = index(seat, n) else {
            label(
                ui,
                pos2(x, y + 165.),
                format!("Enter a seat from 1 to {n}."),
                16.,
                GOLD,
            );
            return;
        };
        let after = self
            .transfer
            .as_ref()
            .map(|change| &change.after.players[i]);
        if after.is_some() {
            right(
                ui,
                pos2(r.right(), cy),
                "Prize EV is the average payout.",
                14.,
                MUTED,
            );
        }
        let row = &rows[i];
        let ends = [x + w * 0.45, x + w * 0.72, r.right() - 10.];
        let top = y + 151.;
        heading(ui, pos2(x + 9., top), format!("Seat {}", i + 1), 16., MINT);
        if after.is_some() {
            for (end, title) in ends.into_iter().zip(["Before", "After", "Change"]) {
                right(ui, pos2(end, top), title, 14., MUTED);
            }
        } else {
            right(ui, pos2(ends[2], top), "Estimate", 14., MUTED);
        }
        let metrics = |p: &icm::Player| {
            [
                p.stack,
                p.expected_prize,
                p.finish[0],
                if paid == n {
                    1.
                } else {
                    p.finish[..paid].iter().sum::<f64>().min(1.)
                },
            ]
        };
        let before = metrics(row);
        let later = after.map(metrics);
        for (j, name) in ["Chips", "Prize EV", "First place", "Any prize"]
            .into_iter()
            .enumerate()
        {
            let cy = top + 30. + j as f32 * 31.;
            if j == 1 {
                ui.painter()
                    .rect_filled(rect(x, cy - 15., w, 30.), 6, rgb(25, 60, 62));
            }
            let format = |v: f64| match j {
                1 if v > 0. && v < 0.00005 => "<0.0001".to_owned(),
                0 | 1 => amount(v),
                3 if paid == n => "100.0000%".to_owned(),
                _ => chance(v),
            };
            label(ui, pos2(x + 9., cy), name, 15., TEXT);
            if let Some(later) = later {
                let d = (later[j] - before[j]) * if j < 2 { 1. } else { 100. };
                right(ui, pos2(ends[0], cy), format(before[j]), 16., TEXT);
                right(ui, pos2(ends[1], cy), format(later[j]), 16., TEXT);
                let change = if j < 2 {
                    delta(d)
                } else {
                    format!("{} pp", delta(d))
                };
                right(ui, pos2(ends[2], cy), change, 15., color(d));
            } else {
                right(ui, pos2(ends[2], cy), format(before[j]), 16., TEXT);
            }
        }
        self.ladder(ui, r.with_min_y(top + 166.), ends, row, after);
    }

    fn effects(&self, ui: &Ui, r: Rect, seat: &mut String) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let rows = &self.before.players;
        let n = rows.len();
        if let Some(change) = &self.transfer {
            let diff = |i: usize| change.after.players[i].expected_prize - rows[i].expected_prize;
            let others = change.others;
            let effect = |pos, v: f64| {
                label(
                    ui,
                    pos,
                    format!("{} prize EV", delta(v)),
                    if v.abs() >= 1e6 { 13. } else { 15. },
                    color(v),
                )
            };
            let step = (w + 8.) / 3.;
            for (j, i) in [change.from, change.to].into_iter().enumerate() {
                let tile = rect(x + step * j as f32, y + 21., step - 8., 54.);
                let b = hit(ui, tile, ("transfer", i));
                let name = format!("Seat {}", i + 1);
                b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                if b.clicked() {
                    *seat = (i + 1).to_string();
                }
                ui.painter().rect_filled(tile, 8, WELL);
                outline(
                    ui,
                    tile,
                    8,
                    if b.hovered() || b.has_focus() || index(seat, n) == Some(i) {
                        MINT
                    } else {
                        LINE
                    },
                );
                heading(ui, tile.min + vec2(11., 16.), name, 14., TEXT);
                right(
                    ui,
                    tile.right_top() + vec2(-11., 16.),
                    if j == 0 { "From" } else { "To" },
                    13.,
                    MUTED,
                );
                effect(tile.min + vec2(11., 38.), diff(i));
            }
            let start = x + 2. * step + 6.;
            label(
                ui,
                pos2(start, y + 37.),
                "All other seats together",
                14.,
                MUTED,
            );
            effect(pos2(start, y + 59.), others);
        } else {
            paragraph(
                ui,
                r.with_min_y(y + 26.),
                "Prize EV is the average payout in your prize units. Turn on the chip transfer to see how a change affects other seats.",
                MUTED,
            );
        }
    }

    fn ladder(
        &self,
        ui: &mut Ui,
        r: Rect,
        ends: [f32; 3],
        row: &icm::Player,
        after: Option<&icm::Player>,
    ) {
        let top = r.top();
        let x = r.left();
        let w = r.width();

        heading(ui, pos2(x, top), "Prize ladder", 17., TEXT);
        if after.is_some() {
            right(
                ui,
                pos2(r.right(), top),
                "pp = percentage points",
                14.,
                MUTED,
            );
        }
        let header = top + 28.;
        label(ui, pos2(x, header), "Place", 14., MUTED);
        right(ui, pos2(ends[0], header), "Payout", 14., MUTED);
        if after.is_some() {
            right(ui, pos2(ends[1], header), "Before", 14., MUTED);
        }
        right(
            ui,
            pos2(ends[2], header),
            if after.is_some() { "After" } else { "Chance" },
            14.,
            MUTED,
        );
        let list = r.with_min_y(header + 14.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("field ladder", self.prizes.len()))
                .max_rect(list),
        );
        child.shrink_clip_rect(list);
        let row_height = if list.height() < 115. { 24. } else { 29. };
        ScrollArea::vertical().show_rows(
            &mut child,
            row_height,
            self.prizes.len(),
            |ui, visible| {
                for k in visible {
                    let (_, tile) = ui.allocate_space(vec2(w - 12., row_height));
                    let cy = tile.center().y - 3.;
                    label(ui, pos2(x, cy), format!("#{}", k + 1), 14., TEXT);
                    right(ui, pos2(ends[0], cy), amount(self.prizes[k]), 15., TEXT);
                    if self.prizes[0] > 0. {
                        meter(
                            ui,
                            rect(x, tile.bottom() - 3., ends[0] - x, 3.),
                            self.prizes[k] / self.prizes[0],
                            BLUE,
                        );
                    }
                    if let Some(p) = after {
                        right(ui, pos2(ends[1], cy), chance(row.finish[k]), 15., TEXT);
                        right(ui, pos2(ends[2], cy), chance(p.finish[k]), 15., MINT);
                    } else {
                        right(ui, pos2(ends[2], cy), chance(row.finish[k]), 15., TEXT);
                    }
                }
            },
        );
    }
}

fn color(value: f64) -> Color32 {
    if value.abs() < 0.00005 {
        TEXT
    } else if value > 0. {
        MINT
    } else {
        CORAL
    }
}
