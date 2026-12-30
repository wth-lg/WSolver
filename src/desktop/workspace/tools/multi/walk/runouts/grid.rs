use super::*;

fn color(change: f64, range: f64) -> Color32 {
    if change.abs() < 0.0005 {
        return WELL;
    }
    let high = if change > 0. {
        rgb(26, 98, 88)
    } else {
        rgb(121, 55, 61)
    };
    WELL.lerp_to_gamma(high, (change.abs() / range).sqrt() as f32)
}

fn price(net: f64) -> String {
    if net.abs() >= 1000. {
        format!("{net:+.0}")
    } else if net.abs() >= 100. {
        format!("{net:+.1}")
    } else if net.abs() < 0.005 {
        "0.00".into()
    } else {
        format!("{net:+.2}")
    }
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    view: &CardBreakdown,
    seat: usize,
    metric: Metric,
    selected: &mut Option<Card>,
) {
    let amount = |v: [f64; 3]| v[seat] / 100.;
    let avg = view.net.map_or(0., amount);
    let delta = |row: &CardPrice| row.value.net.map(|v| amount(v) - avg);
    let span = view
        .rows
        .iter()
        .filter_map(delta)
        .map(f64::abs)
        .fold(0., f64::max);
    let peak = view
        .rows
        .iter()
        .filter_map(|r| r.value.probability)
        .fold(0., f64::max);
    if selected.is_none() {
        *selected = view
            .rows
            .iter()
            .filter(|p| p.value.net.is_some())
            .max_by(|a, b| delta(a).unwrap().total_cmp(&delta(b).unwrap()))
            .map(|v| v.card);
        if selected.is_some() {
            ui.ctx().request_discard("Highlight a priced outcome");
        }
    }
    let size = vec2((r.width() + 6.) / 13., (r.height() + 7.) / 4.);
    for suit in 0..4 {
        for rank in 0..13 {
            let c = 4 * (12 - rank) + 3 - suit;
            let tile = rect(
                r.left() + size.x * rank as f32,
                r.top() + size.y * suit as f32,
                size.x - 6.,
                size.y - 7.,
            );
            let Some(row) = view.rows.iter().find(|v| v.card == c) else {
                ui.painter().rect_filled(tile, 8, WELL);
                ui.painter()
                    .text(tile.center(), Align2::CENTER_CENTER, "—", bold(16.), LINE);
                continue;
            };
            let active = *selected == Some(c);
            let cell = hit(ui, tile, ("price card", c));
            let name = card_names(&[c]);
            let value = match metric {
                Metric::Net => row.value.net.map(|v| price(amount(v))),
                Metric::Change => delta(row).map(price),
                Metric::Chance => row.value.probability.map(|v| {
                    if v > 0. && v < 0.0001 {
                        "<0.01%".into()
                    } else {
                        format!("{:.2}%", v * 100.)
                    }
                }),
            }
            .unwrap_or_else(|| "—".into());
            let detail = if let (Some(p), Some(net)) = (row.value.probability, row.value.net) {
                format!(
                    "{} chance. Seat {} net {} bb. {} bb vs average.",
                    frequency(p),
                    seat + 1,
                    net_bb(amount(net)),
                    net_bb(amount(net) - avg)
                )
            } else {
                "No deals take this line with this card.".into()
            };
            cell.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, active, format!("Inspect {name}"))
            });
            ui.ctx().accesskit_node_builder(cell.id, |node| {
                node.set_selected(active);
                node.set_description(detail.clone());
            });
            if cell.clicked() {
                *selected = Some(c);
                ui.ctx().request_discard("Inspect a possible card");
            }
            let bg = if metric == Metric::Chance && peak > 0. {
                let t = row.value.probability.unwrap_or(0.) / peak;
                WELL.lerp_to_gamma(rgb(51, 84, 151), (t * t * t) as f32)
            } else {
                color(delta(row).unwrap_or_default(), span)
            };
            ui.painter().rect_filled(tile, 8, bg);
            if active || cell.has_focus() || cell.hovered() {
                ui.painter().rect_stroke(
                    tile,
                    8,
                    Stroke::new(2., if active { TEXT } else { BLUE }),
                    StrokeKind::Inside,
                );
            }
            let scale = (tile.height() / 70.)
                .min(tile.width() / 68.)
                .clamp(0.9, 1.42);
            let badge = Rect::from_center_size(
                tile.center_top() + vec2(0., tile.height() * 0.31),
                vec2(37., 22.) * scale,
            );
            card_badge(ui, badge, c);
            ui.painter().text(
                tile.center_top() + vec2(0., tile.height() * 0.73),
                Align2::CENTER_CENTER,
                value,
                bold(15. * scale),
                TEXT,
            );
            cell.on_hover_text(format!("{name}  ·  {detail}"));
        }
    }
}
