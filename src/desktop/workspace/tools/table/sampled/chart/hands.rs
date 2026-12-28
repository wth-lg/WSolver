use super::{Profile, color, key};
use crate::desktop::{model::class, paint::*};
use chop_solver::{cards::card_name, equity::combo_cards};
use eframe::egui::*;
use wsolver::table::sampled::chart::{Chart, Row};

pub(super) fn grid(
    ui: &Ui,
    r: Rect,
    c: &Chart,
    selected: usize,
    profile: &Profile,
) -> Option<usize> {
    heading(ui, r.min + vec2(0., 12.), "Trained mix", 18., TEXT);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        "Arrow keys to browse  ·  s suited, o offsuit",
        14.,
        MUTED,
    );
    let body = r.with_min_y(r.top() + 35.).with_max_y(r.bottom() - 54.);
    let size = (body.size() + vec2(2., 2.)) / 13.;
    let tile = |i: usize| {
        let corner = body.min + vec2((i % 13) as f32 * size.x, (i / 13) as f32 * size.y);
        Rect::from_min_size(corner, size - vec2(2., 2.))
    };
    let response = hit(ui, body, "sampled hand grid");
    let hover = response
        .hover_pos()
        .and_then(|p| (0..169).find(|&i| tile(i).contains(p)));
    let new = if response.clicked_by(PointerButton::Primary) {
        response.request_focus();
        hover
    } else {
        [
            (Key::ArrowLeft, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, -13),
            (Key::ArrowDown, 13),
        ]
        .into_iter()
        .find(|&(k, _)| key(ui, k))
        .map(|(_, d)| selected.saturating_add_signed(d).min(168))
    };
    let active = new.unwrap_or(selected);
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!(
                "Starting hands. {}. Use arrows to change hand.",
                class(active)
            ),
        )
    });
    let font = bold((size.x * 0.36).clamp(11., 15.));
    for (i, row) in c.classes.iter().enumerate() {
        let a = tile(i);
        let mix = row.conditional.as_ref().and_then(|v| v.mix.as_ref());
        let (bg, fg) = if i == active {
            (TEXT, INK)
        } else if row.combos == 0 {
            (WELL, rgb(114, 129, 150))
        } else if mix.is_none() {
            (rgb(55, 46, 37), GOLD)
        } else {
            (rgb(47, 60, 80), TEXT)
        };
        ui.painter().rect_filled(a, 3, bg);
        let mut text = a;
        if let Some(mix) = mix {
            text.max.y -= a.height() * 0.25;
            let mut band = a.with_min_y(text.bottom());
            for (j, &p) in mix.iter().enumerate() {
                if p > 0. && band.is_positive() {
                    ui.painter().rect_filled(band, 0, color(c, j));
                    band.min.x += a.width() * p as f32;
                }
            }
        }
        ui.painter().text(
            text.center(),
            Align2::CENTER_CENTER,
            class(i),
            font.clone(),
            fg,
        );
        if i == active || hover == Some(i) {
            outline(ui, a.expand(1.), 3, if i == active { TEXT } else { BLUE });
        }
    }
    let report = &profile.report;
    let sample = format!(
        "Fresh deals {}  ·  Training deals {}  ·  Seed {}",
        c.interval.accepted, report.accepted, report.seed
    );
    label(ui, r.left_bottom() - vec2(0., 34.), sample, 14., TEXT);
    let info = format!(
        "Training {} × {} tries  ·  No bar means no measured mix",
        report.iterations + report.empty_batches,
        report.batch_size
    );
    label(ui, r.left_bottom() - vec2(0., 11.), info, 14., MUTED);
    new
}

pub(super) fn pick<'a>(ui: &Ui, r: Rect, c: &'a Chart, i: usize, index: &mut usize) -> &'a Row {
    let row = &c.classes[i];
    heading(ui, r.left_center(), class(i), 28., TEXT);
    let n = row.combos;
    if n == 0 {
        return row;
    }
    if n == 1 {
        *index = 1;
    } else {
        let tile = |dx, w| rect(r.right() - dx, r.center().y - 17., w, 34.);
        if button(
            ui,
            tile(222., 82.),
            &format!("All {n}"),
            (*index == 0).then_some(BLUE),
        ) {
            *index = 0;
        }
        if button(ui, tile(132., 62.), "Prev", None) || key(ui, Key::PageUp) {
            *index = if *index <= 1 { n } else { *index - 1 };
        }
        if button(ui, tile(62., 62.), "Next", None) || key(ui, Key::PageDown) {
            *index = *index % n + 1;
        }
    }
    if *index == 0 {
        label(
            ui,
            r.left_center() + vec2(78., 0.),
            "All combinations",
            16.,
            TEXT,
        );
        return row;
    }
    let h = c
        .combos
        .iter()
        .filter(|h| h.class == i)
        .nth(*index - 1)
        .unwrap();
    let cards = combo_cards(h.combo as usize);
    for (k, card_id) in cards.into_iter().enumerate() {
        card(
            ui,
            rect(r.left() + 75. + k as f32 * 37., r.top() + 2., 33., 46.),
            card_id,
        );
    }
    let [a, b] = cards.map(card_name);
    let at = r.left_center() + vec2(158., 0.);
    heading(ui, at - vec2(0., 10.), format!("{a}{b}"), 16., TEXT);
    label(
        ui,
        at + vec2(0., 12.),
        format!("{} of {n}", *index),
        14.,
        MUTED,
    );
    &h.row
}
