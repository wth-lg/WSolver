use super::super::{inspect::used_method, percent};
use super::{Changes, points, table};
use crate::desktop::{model::chips, paint::*};
use chop_solver::cards::card_name;
use eframe::egui::*;
use wsolver::reports::flops::strategy::{Status, delta::Sort};

impl Changes {
    pub(super) fn boards(&mut self, ui: &mut Ui, r: Rect) {
        panel(ui, r);
        let wide = r.width() >= 856.;
        let step = (r.width() - 130.) / if wide { 6. } else { 4. };
        let x = |i: usize| r.left() + 108. + step * i as f32;
        let y = r.top() + 26.;
        heading(ui, pos2(r.left() + 15., y), "Flop", 15., TEXT);
        for (i, (name, by)) in [
            ("A rate", Sort::Left),
            ("B rate", Sort::Right),
            ("B − A", Sort::Change),
            ("Size", Sort::AbsoluteChange),
        ]
        .into_iter()
        .enumerate()
        {
            let active = by == self.sort;
            let button = keyed_button(
                ui,
                rect(x(i), y - 16., step - 8., 32.),
                name,
                active.then_some(MINT),
                ("sort", i),
            );
            if active {
                super::super::chevron(ui, button.rect, self.descending, INK);
            }
            let direction = if active && self.descending {
                "ascending"
            } else {
                "descending"
            };
            let sort = ["A rate", "B rate", "signed change", "absolute change"][i];
            button.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    button.enabled(),
                    format!("Sort {sort} {direction}"),
                )
            });
            let mut hint = format!("Sort {sort} {direction}");
            if by == Sort::AbsoluteChange {
                hint.push_str(". A full bar is the largest change in either direction.");
            }
            if button.on_hover_text(hint).clicked() {
                self.descending = !active || !self.descending;
                self.sort = by;
                self.view.sort(by, self.descending);
                self.reveal = true;
                ui.ctx().request_discard("Sort shared flops");
            }
        }
        if wide {
            heading(ui, pos2(x(4), y), "Reach A", 14., MUTED);
            heading(ui, pos2(x(5), y), "Reach B", 14., MUTED);
        }
        let max = self
            .view
            .rows
            .iter()
            .filter_map(|r| r.change.map(f64::abs))
            .fold(0., f64::max);
        let area = r.shrink(8.).with_min_y(y + 25.);
        let mut list = ui.new_child(UiBuilder::new().max_rect(area).id_salt("paired flops"));
        list.shrink_clip_rect(area);
        list.spacing_mut().item_spacing.y = 2.;
        let height = (area.height() / 6. - 2.).floor().clamp(44., 56.);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut list, |ui| {
                for row in &self.view.rows {
                    let (_, tile) = ui.allocate_space(vec2(area.width() - 10., height));
                    let button = hit(ui, tile, ("paired", row.cards));
                    if button.clicked() {
                        self.selected = row.cards;
                    }
                    let selected = self.selected == row.cards;
                    if self.reveal && selected {
                        button.scroll_to_me(Some(Align::Min));
                        self.reveal = false;
                    }
                    if button.gained_focus() {
                        button.scroll_to_me(None);
                    }
                    let rates = row
                        .frequencies
                        .map(|f| f.map_or_else(|| "—".into(), table::frequency));
                    let (change, color) = match (row.indices, row.change) {
                        (_, Some(c)) => (format!("{} pts", points(c)), MINT),
                        ([None, _], _) => ("B only".into(), GOLD),
                        ([_, None], _) => ("A only".into(), GOLD),
                        _ => ("Excluded".into(), GOLD),
                    };
                    button.widget_info(|| {
                        let cards = card_names(&row.cards);
                        let [a, b] = &rates;
                        let name = format!("{cards} · A {a} · B {b} · {change}");
                        WidgetInfo::selected(Role::Button, button.enabled(), selected, name)
                    });
                    ui.ctx()
                        .accesskit_node_builder(button.id, |node| node.set_selected(selected));
                    if !ui.is_rect_visible(tile) {
                        continue;
                    }
                    if selected || button.hovered() {
                        ui.painter().rect_filled(
                            tile,
                            7,
                            if selected { rgb(26, 57, 61) } else { WELL },
                        );
                    }
                    if button.has_focus() {
                        outline(ui, tile, 7, TEXT);
                    }
                    let y = tile.center().y;
                    for (i, c) in row.cards.into_iter().enumerate() {
                        card(
                            ui,
                            rect(tile.left() + 5. + i as f32 * 28., y - 18., 24., 36.),
                            c,
                        );
                    }
                    for (i, v) in rates.iter().enumerate() {
                        table::fit(ui, rect(x(i), y - 14., step - 4., 28.), v, 15., TEXT);
                    }
                    heading(ui, pos2(x(2), y), change, 15., color);
                    if let Some(change) = row.change {
                        let track = rect(x(3), y - 3., step - 13., 6.);
                        ui.painter().rect_filled(track, 3, LINE);
                        if change != 0. {
                            let width = track.width() * (change.abs() / max) as f32;
                            ui.painter().rect_filled(
                                track.with_max_x(track.left() + width),
                                3,
                                MINT,
                            );
                        }
                    }
                    if wide {
                        for (i, k) in row.indices.iter().enumerate() {
                            let reach = k.and_then(|k| {
                                self.sources[i].model.report().rows[k].line_probability
                            });
                            let text = if row.frequencies[i].is_some() {
                                reach.map(table::frequency)
                            } else {
                                None
                            };
                            table::fit(
                                ui,
                                rect(x(i + 4), y - 14., step - 4., 28.),
                                text.as_deref().unwrap_or("—"),
                                13.,
                                MUTED,
                            );
                        }
                    }
                }
            });
    }

    pub(super) fn detail(&self, ui: &mut Ui, r: Rect) {
        panel(ui, r);
        let row = self
            .view
            .rows
            .iter()
            .find(|r| r.cards == self.selected)
            .unwrap();
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(r.shrink(15.))
                .id_salt(("quality", row.cards)),
        );
        ScrollArea::vertical().show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 6.;
            ui.label(
                RichText::new(format!(
                    "{}   ·   Board details",
                    row.cards.map(card_name).join(" ")
                ))
                .font(bold(17.)),
            );
            for (i, source) in self.sources.iter().enumerate() {
                ui.separator();
                ui.label(
                    RichText::new(format!("{}   {}", ["A", "B"][i], source.name))
                        .color([MINT, BLUE][i])
                        .font(bold(15.)),
                );
                let Some(index) = row.indices[i] else {
                    ui.label("Not selected in this report.");
                    continue;
                };
                let data = &source.model.report().rows[index];
                let m = data.measurement.as_ref();
                if !matches!(data.status, Status::Complete(_)) {
                    ui.colored_label(GOLD, table::missing(&data.status, m.map(|m| m.stopped)));
                } else if let Some(reach) = data.line_probability {
                    ui.label(format!(
                        "Chance {}   ·   Reach {}",
                        percent(data.flop.probability),
                        percent(reach)
                    ));
                }
                if let Some(m) = m {
                    let method = used_method(&source.method, source.model.runs()[index].method);
                    ui.label(format!("{method}   ·   {} iterations", m.iterations));
                    ui.label(format!(
                        "Gap {} of pot   ·   Goal {}%",
                        table::gap(m.gap_pct),
                        chips(source.model.template().target_exploitability)
                    ));
                }
            }
        });
    }
}
