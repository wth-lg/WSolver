use super::{Moves, Prices, Study, rate};
use crate::desktop::{model::class_index, paint::*};
use chop_solver::equity::combo_index;
use eframe::egui::*;

pub(super) fn choose(
    ui: &Ui,
    r: Rect,
    prices: &Prices,
    study: &Study,
    index: usize,
    error: Option<&str>,
) -> Option<[u8; 2]> {
    let row = &prices.classes[index];
    let note = if let Some(message) = error {
        message
    } else if row.combos == 0 {
        "No combination is possible. Try a different hand in the grid."
    } else {
        "Pick a hand to check both moves. A star marks hands missed by the range sample. A dash means no training."
    };
    let hint = r.with_min_y(r.bottom() - 62.);
    paragraph(ui, hint, note, if error.is_some() { GOLD } else { MUTED });
    readout(ui, hint, "how to reprice", || note.into());
    let m = Moves::new(prices);
    let title = format!(
        "{} available   ·   Trained {} frequency",
        row.combos,
        m.right.to_lowercase()
    );
    heading(ui, r.left_top() + vec2(0., 11.), &title, 16., TEXT);
    readout(ui, r.with_max_y(r.top() + 22.), "available suits", || {
        title.clone()
    });
    let step = ((r.height() - 95.) / 6.).min(68.);
    let width = (r.width() + 8.) / 2.;
    let (i, j) = ((index / 13) as u8, (index % 13) as u8);
    let mut shown = 0;
    for s in 0..4 {
        for t in 0..4 {
            let cards = [4 * (12 - i.min(j)) + s, 4 * (12 - i.max(j)) + t];
            if (i == j && s >= t) || class_index(cards) != index {
                continue;
            }
            let id = combo_index(cards[0], cards[1]) as u16;
            let Some(hand) = prices.hand(id) else {
                continue;
            };
            let cell = rect(
                r.left() + (shown % 2) as f32 * width,
                r.top() + 29. + (shown / 2) as f32 * step,
                width - 8.,
                step - 6.,
            );
            shown += 1;
            let response = keyed_button(ui, cell, "", None, ("price suits", id));
            let star = if hand.conditional.is_none() { " *" } else { "" };
            let label = study
                .hand(prices.node, id)
                .filter(|r| r.coverage.counterfactual > 0)
                .map(|v| rate(v.strategy()[1]) + star);
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!(
                        "Price {}. {} {}",
                        card_names(&cards),
                        m.right,
                        label.as_deref().unwrap_or("unavailable")
                    ),
                )
            });
            let h = (cell.height() - 9.).min(44.);
            for (k, c) in cards.into_iter().enumerate() {
                card(
                    ui,
                    rect(
                        cell.left() + 9. + k as f32 * (h * 0.73 + 5.),
                        cell.center().y - h / 2.,
                        h * 0.73,
                        h,
                    ),
                    c,
                );
            }
            right(
                ui,
                cell.right_center() - vec2(13., 0.),
                label.as_deref().unwrap_or("—"),
                15.,
                if label.is_some() { m.second } else { MUTED },
            );
            if response.clicked() {
                return Some(cards);
            }
        }
    }
    None
}
