//! A fresh physical board conditional on the preflop game and public filter.
//! Postflop action reach is unknown for most of the 22,100 boards.
use super::{Catalog, Filter, Scope, repeating};
use crate::desktop::{library::cash::practice::cards, paint::*};
use chop_solver::cards::Card;
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};

pub(super) struct Draw {
    cards: [Card; 3],
    chance: f64,
}

fn pick(filter: &Filter, catalog: &Catalog, unit: f64) -> Option<Draw> {
    if !(0.0..1.).contains(&unit) {
        return None;
    }
    let selected = catalog.select(|f| filter.matches(f));
    let mut end = 0.;
    let mut last = None;
    for (flop, chance) in selected.conditional() {
        last = Some(Draw {
            cards: flop.cards,
            chance,
        });
        end += chance;
        if unit < end {
            break;
        }
    }
    // Assign any final rounding remainder to the last positive interval.
    last
}

pub(super) fn offer(
    ui: &Ui,
    area: Rect,
    catalog: &Catalog,
    filter: &Filter,
    scope: Scope,
    shown: &mut Option<Draw>,
) -> Option<[Card; 3]> {
    if scope.chance <= 0. || filter.cards.len() == 3 {
        return None;
    }
    let at = |x, y| area.min + vec2(x, y);
    let slot = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let title = if shown.is_some() {
        "Deal again"
    } else {
        "Deal a flop"
    };
    let draw = keyed_button(
        ui,
        slot(0., 8., 119., 40.),
        title,
        Some(BLUE),
        "chance draw",
    );
    draw.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
    if draw.clicked() && !repeating(ui) {
        let unit = (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64;
        *shown = pick(filter, catalog, unit);
        ui.ctx().request_discard("Draw from matching flops");
        return None;
    }
    let Some(sample) = shown else {
        let how = "By chance after preflop.\nIncludes unsaved flops.";
        label(ui, at(137., 28.), how, 15., MUTED);
        readout(ui, slot(130., 0., 299., 58.), "draw guide", || how.into());
        return None;
    };
    cards(ui, at(132., 4.), &sample.cards, 34.);
    let chance = format!("{:.5}% of matches", sample.chance * 100.);
    label(ui, at(270., 49.), &chance, 14., MUTED);
    readout(ui, slot(126., 0., 135., 58.), "chance cards", || {
        format!(
            "{}. {chance} by preflop deal chance.",
            card_names(&sample.cards)
        )
    });
    if button(ui, slot(269., 0., 166., 34.), "Use this flop", Some(MINT)) && !repeating(ui) {
        return Some(sample.cards);
    }
    None
}
