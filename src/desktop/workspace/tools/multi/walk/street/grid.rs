use super::*;

pub(super) fn rate(p: Option<f64>) -> String {
    p.map_or_else(|| "—".into(), frequency)
}

fn short(p: f64) -> String {
    if p == 0. || p == 1. {
        return frequency(p);
    }
    if p < 0.001 {
        "<0.1%".into()
    } else if p > 0.999 {
        ">99.9%".into()
    } else {
        format!("{:.1}%", p * 100.)
    }
}

pub(super) enum Metric<'a> {
    Action(usize, &'a str),
    Values(values::Scale),
}

fn action_tile(
    row: &wsolver::three::physical::StreetCard,
    i: usize,
    name: &str,
) -> (String, Color32, String) {
    let p = row.rates.as_ref().map(|v| v[i]);
    let detail = p.map_or_else(
        || "This line is never played here.".to_owned(),
        |p| {
            format!(
                "{name} {}. Card chance {}. Before bets {}. Line given this card {}.",
                frequency(p),
                rate(row.probability),
                frequency(row.prior_probability),
                crate::desktop::deal::frequency(row.reach)
            )
        },
    );

    let bg = WELL.lerp_to_gamma(rgb(24, 102, 90), p.unwrap_or_default().sqrt() as f32);
    (p.map_or_else(|| "—".into(), short), bg, detail)
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    view: &StreetReport,
    metric: Metric<'_>,
    selected: &mut Option<Card>,
) {
    let size = vec2((r.width() + 6.) / 13., (r.height() + 6.) / 4.);
    for suit in 0..4 {
        for rank in 0..13 {
            let c = 4 * (12 - rank) + 3 - suit;
            let tile = rect(
                r.left() + size.x * rank as f32,
                r.top() + size.y * suit as f32,
                size.x - 6.,
                size.y - 6.,
            );
            let Some(row) = view.rows.iter().find(|a| a.card == c) else {
                ui.painter().rect_filled(tile, 8, WELL);
                ui.painter()
                    .text(tile.center(), Align2::CENTER_CENTER, "—", bold(16.), LINE);
                continue;
            };
            let (value, bg, detail) = match &metric {
                Metric::Values(scale) => scale.tile(row),
                Metric::Action(i, name) => action_tile(row, *i, name),
            };
            let active = *selected == Some(c);
            let cell = hit(ui, tile, ("strategy card", c));
            let caption = card_names(&[c]);
            cell.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    true,
                    active,
                    format!("Compare {caption}"),
                )
            });
            ui.ctx().accesskit_node_builder(cell.id, |node| {
                node.set_selected(active);
                node.set_description(detail.clone());
            });
            if cell.clicked() {
                *selected = Some(c);
                ui.ctx().request_discard("Compare the selected card");
            }
            ui.painter().rect_filled(tile, 8, bg);
            if active || cell.has_focus() || cell.hovered() {
                outline(ui, tile, 8, if active { TEXT } else { BLUE });
            }
            let scale = (tile.height() / 67.)
                .min(tile.width() / 69.)
                .clamp(0.84, 1.42);
            let at = |h| tile.center_top() + vec2(0., tile.height() * h);
            card_badge(
                ui,
                Rect::from_center_size(at(0.30), vec2(37., 22.) * scale),
                c,
            );
            ui.painter().text(
                at(0.74),
                Align2::CENTER_CENTER,
                value,
                bold(15. * scale),
                TEXT,
            );
            cell.on_hover_text(format!("{caption}  ·  {detail}"));
        }
    }
}
