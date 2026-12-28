use super::{SEAT, action_name, percent};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use wsolver::table::{Action, heads_up::Chart};

pub(super) fn color(action: Action, cap: u32) -> Color32 {
    match action {
        Action::Fold => rgb(142, 165, 201),
        Action::Check | Action::Call => MINT,
        Action::RaiseTo(to) if to == cap => CORAL,
        Action::RaiseTo(_) => GOLD,
    }
}

pub(super) fn show(ui: &Ui, r: Rect, chart: &Chart, cap: u32, hand: &mut usize, focus: bool) {
    let title = "Starting hands";
    heading(ui, r.min + vec2(0., 12.), title, 18., TEXT);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        "Arrow keys  ·  s suited, o offsuit",
        14.,
        MUTED,
    );
    let (grid, size) = geometry(r);
    let control = hit(ui, grid, "heads-up hand");
    if focus || control.clicked() {
        control.request_focus();
    }
    if control.has_focus() && control.enabled() && control.sense.senses_click() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                control.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        for (key, step) in [
            (Key::ArrowLeft, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, -13),
            (Key::ArrowDown, 13),
        ] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                *hand = hand
                    .saturating_add_signed(step)
                    .min(chart.classes.len() - 1);
            }
        }
    }
    let hovered = control
        .hover_pos()
        .filter(|pos| grid.contains(*pos))
        .map(|pos| {
            let delta = pos - grid.min;
            (delta.y / size.y) as usize * 13 + (delta.x / size.x) as usize
        });
    if control.clicked_by(PointerButton::Primary)
        && let Some(index) = hovered
    {
        *hand = index;
    }
    control.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            control.enabled(),
            format!(
                "{title}. {}. Use arrow keys to select a hand. s means suited and o means offsuit.",
                describe(chart, cap, *hand)
            ),
        )
    });
    if control.has_focus() {
        outline(ui, grid.expand(5.), 5, TEXT);
    }
    if let Some(i) = hovered {
        control.on_hover_text(describe(chart, cap, i));
    }
    draw(ui, r, chart, cap, *hand, Mark::Hover(hovered));
}

fn describe(chart: &Chart, cap: u32, i: usize) -> String {
    let Some(row) = &chart.classes[i] else {
        return format!("{} has no reach here", class(i));
    };
    let mut text = class(i);
    for (a, v) in chart.actions.iter().zip(row.choices()) {
        text.push_str(&format!(
            " · {} {}",
            action_name(*a, cap, chart.node == 0),
            percent(v.probability)
        ));
    }
    text
}

pub(super) fn previous(ui: &Ui, r: Rect, chart: &Chart, cap: u32, hand: usize, taken: Action) {
    let title = format!("Previous decision  ·  {}", SEAT[chart.actor]);
    heading(ui, r.min + vec2(0., 12.), &title, 18., TEXT);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        format!("{}  ·  Read only", class(hand)),
        15.,
        MUTED,
    );
    readout(ui, r, "previous hands", || {
        format!(
            "{title}. Read only. {}. Back to change the selected hand.",
            describe(chart, cap, hand)
        )
    });
    draw(ui, r, chart, cap, hand, Mark::Taken(taken));
}

fn geometry(r: Rect) -> (Rect, Vec2) {
    let grid = r.with_min_y(r.top() + 36.).with_max_y(r.bottom() - 38.);
    let size = (grid.size() + vec2(2., 2.)) / 13.;
    (grid, size)
}

#[derive(PartialEq)]
enum Mark {
    Hover(Option<usize>),
    Taken(Action),
}

fn draw(ui: &Ui, r: Rect, chart: &Chart, cap: u32, hand: usize, mark: Mark) {
    let (grid, size) = geometry(r);
    let font = bold((size.x * 0.37).clamp(12., 16.));
    let p = ui.painter();
    for (i, row) in chart.classes.iter().enumerate() {
        let min = grid.min + vec2((i % 13) as f32 * size.x, (i / 13) as f32 * size.y);
        let tile = Rect::from_min_size(min, size - vec2(2., 2.));
        let fg = if let Some(row) = row {
            let mut band = tile;
            for (a, v) in chart.actions.iter().zip(row.choices()) {
                let end = band.left() + tile.width() * v.probability as f32;
                if end > band.left() {
                    p.rect_filled(band.with_max_x(end), 0, color(*a, cap));
                }
                band.min.x = end;
            }
            INK
        } else {
            p.rect_filled(tile, 0, WELL);
            MUTED
        };
        if i == hand {
            p.rect_filled(tile, 2, INK);
            p.rect_stroke(
                tile.expand(1.),
                3,
                Stroke::new(2., TEXT),
                StrokeKind::Inside,
            );
        } else if mark == Mark::Hover(Some(i)) {
            outline(ui, tile, 0, INK);
        }
        p.text(
            tile.center(),
            Align2::CENTER_CENTER,
            class(i),
            font.clone(),
            if i == hand { TEXT } else { fg },
        );
    }
    let mut x = r.left();
    for &action in &chart.actions {
        let name = action_name(action, cap, chart.node == 0);
        let y = r.bottom() - 12.;
        p.rect_filled(rect(x, y - 6., 12., 12.), 3, color(action, cap));
        let text = p.text(
            pos2(x + 18., y),
            Align2::LEFT_CENTER,
            name,
            if mark == Mark::Taken(action) {
                bold(14.)
            } else {
                FontId::proportional(14.)
            },
            TEXT,
        );
        if mark == Mark::Taken(action) {
            p.line_segment(
                [pos2(x, y + 12.), pos2(text.right(), y + 12.)],
                Stroke::new(2., color(action, cap)),
            );
        }
        x = text.right() + 20.;
    }
}
