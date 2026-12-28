//! Each cell shows a deal-weighted class. Only selecting a new class picks a combo.
use super::*;
use crate::desktop::model::Cell;
use eframe::egui::emath::GuiRounding;

pub(super) fn hand_grid(ui: &Ui, r: Rect, node: &Decision, selected: usize) -> Option<usize> {
    let p = ui.painter();
    let gap = vec2(3., 2.);
    let step = (r.size() + gap) / 13.;
    let scale = ui.ctx().pixels_per_point();
    let tile = |i: usize| {
        let min = r.min + vec2((i % 13) as f32 * step.x, (i / 13) as f32 * step.y);
        Rect::from_min_size(min, step - gap).round_to_pixels(scale)
    };
    let id = ui.make_persistent_id("Study hand grid");
    let grid = ui.interact(r, id, Sense::click());
    let hovered = grid.hover_pos().and_then(|pos| {
        node.cells
            .iter()
            .enumerate()
            .position(|(i, c)| !c.indices.is_empty() && tile(i).contains(pos))
    });
    if hovered.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let pointer_click = grid.clicked_by(PointerButton::Primary);
    if pointer_click && hovered.is_some() {
        grid.request_focus();
    }
    let preview = preview(ui, &grid, node, selected, hovered);
    grid.widget_info(|| {
        let cell = preview.unwrap_or(selected);
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!(
                "Hand grid. {}. Live hands, {}. Arrows browse. Return selects a class.",
                chooser::name(cell),
                node.cells[cell].indices.len()
            ),
        )
    });
    let actions: Vec<_> = node
        .actions
        .iter()
        .enumerate()
        .map(|(i, a)| action(a, i))
        .collect();
    let font = bold((step.x * 0.36).min(step.y * 0.60).clamp(11., 15.));
    for (i, cell) in node.cells.iter().enumerate() {
        let area = tile(i);
        let split = (area.top() + (area.height() * 0.64).max(13.)).round_to_pixels(scale);
        let live = !cell.indices.is_empty();
        let focused = preview == Some(i);
        let (bg, fg) = if !live {
            (rgb(29, 38, 52), rgb(127, 143, 164))
        } else if i == selected {
            (TEXT, INK)
        } else if focused {
            (rgb(65, 46, 26), GOLD)
        } else {
            (rgb(49, 62, 81), TEXT)
        };
        p.rect_filled(area, 2, bg);
        if live {
            // Overlap the fills so a thin segment blends into its neighbor, never the label.
            let mut band = area.with_min_y(split);
            for ((_, color), &share) in actions.iter().zip(&cell.mix) {
                if share > 0. && band.is_positive() {
                    p.rect_filled(band, 0, *color);
                    band.min.x += area.width() * share as f32;
                }
            }
        }
        p.text(
            area.with_max_y(split).center(),
            Align2::CENTER_CENTER,
            class(i),
            font.clone(),
            fg,
        );
        if focused || i == selected {
            let color = if focused { GOLD } else { TEXT };
            outline(ui, area.expand(1.), 1, color);
        }
    }
    if let Some(i) = preview {
        // Keep the main grid unobstructed. The comparison picker has no setup column.
        let width = (r.left() - 56.).clamp(248., 324.);
        let (anchor, align, gap) = if r.left() >= 300. {
            (r, emath::RectAlign::LEFT, 36.)
        } else if tile(i).center().y < r.center().y {
            (tile(i), emath::RectAlign::BOTTOM, 6.)
        } else {
            (tile(i), emath::RectAlign::TOP, 6.)
        };
        let mut tip = Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), id, anchor)
            .width(width)
            .gap(gap);
        tip.popup = tip.popup.align(align).frame(
            Frame::popup(ui.style())
                .fill(WELL)
                .inner_margin(13)
                .stroke(Stroke::new(1., GOLD))
                .corner_radius(10),
        );
        tip.show(|ui| readout(ui, i, &node.cells[i], &actions, grid.has_focus()));
    }
    if !grid.clicked() {
        return None;
    }
    let picked = if pointer_click { hovered } else { preview }?;
    (picked != selected).then(|| node.cells[picked].indices[0])
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Cursor {
    #[default]
    Pointer,
    Keys(usize),
    Dismissed,
}

// One Tab stop. Left/right scan in reading order and up/down stay in the column.
fn preview(
    ui: &Ui,
    grid: &Response,
    node: &Decision,
    selected: usize,
    hovered: Option<usize>,
) -> Option<usize> {
    if !grid.enabled() || !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return None;
    }
    let previous = ui
        .data(|data| data.get_temp::<Cursor>(grid.id))
        .unwrap_or_default();
    let mut cursor = previous;
    if grid.clicked_by(PointerButton::Primary) || ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
        cursor = Cursor::Pointer;
    } else if grid.gained_focus() {
        cursor = Cursor::Keys(selected);
    } else if !grid.has_focus() && hovered.is_none() {
        cursor = Cursor::Pointer;
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) && hovered.is_some() {
        cursor = Cursor::Dismissed;
    } else if grid.has_focus()
        && let Some(step) = arrow(ui)
    {
        // egui also queues directional focus traversal before we consume the arrow.
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        let start = if let Cursor::Keys(i) = cursor {
            i
        } else {
            selected
        };
        if let Some(i) = (1..=169)
            .map(|k| (start as i32 + k * step).rem_euclid(169) as usize)
            .find(|&i| !node.cells[i].indices.is_empty())
        {
            cursor = Cursor::Keys(i);
        }
    }
    if cursor != previous {
        ui.data_mut(|data| data.insert_temp(grid.id, cursor));
    }
    match cursor {
        Cursor::Keys(i) if grid.has_focus() && !node.cells[i].indices.is_empty() => Some(i),
        Cursor::Dismissed => None,
        _ => hovered,
    }
}

fn arrow(ui: &Ui) -> Option<i32> {
    ui.input_mut(|i| {
        [
            (Key::ArrowRight, 1),
            (Key::ArrowLeft, -1),
            (Key::ArrowDown, 13),
            (Key::ArrowUp, -13),
        ]
        .into_iter()
        .find_map(|(key, step)| i.consume_key(Modifiers::NONE, key).then_some(step))
    })
}

pub(super) fn percent(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p < 1. - 1e-12 && p > 0.9999 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", p * 100.)
    }
}

fn readout(ui: &mut Ui, index: usize, cell: &Cell, actions: &[(String, Color32)], focused: bool) {
    let (_, a) = ui.allocate_space(vec2(ui.available_width(), 72. + 24. * actions.len() as f32));
    let p = ui.painter();
    let start = a.left_top();
    let count = cell.indices.len();
    heading(ui, start + vec2(0., 9.), class(index), 19., GOLD);
    right(
        ui,
        a.right_top() + vec2(0., 9.),
        format!("{count} live combo{}", if count == 1 { "" } else { "s" }),
        14.,
        TEXT,
    );
    let kind = match (index % 13).cmp(&(index / 13)) {
        std::cmp::Ordering::Equal => "Pair",
        std::cmp::Ordering::Greater => "Suited",
        _ => "Offsuit",
    };
    label(
        ui,
        start + vec2(0., 32.),
        format!("{kind}   ·   Deal share  {}", percent(cell.deal_share)),
        14.,
        MUTED,
    );
    for (j, ((name, color), share)) in actions.iter().zip(&cell.mix).enumerate() {
        let y = a.top() + 60. + 24. * j as f32;
        p.rect_filled(rect(a.left(), y - 5., 10., 10.), 3, *color);
        p.text(
            pos2(a.left() + 18., y),
            Align2::LEFT_CENTER,
            name,
            fit(ui, name, 14., a.width() - 86.),
            TEXT,
        );
        right(ui, pos2(a.right(), y), percent(*share), 14., TEXT);
    }
    label(
        ui,
        a.left_bottom(),
        if focused {
            "Arrows browse   ·   Enter selects"
        } else {
            "Click to select and use arrow keys"
        },
        13.,
        MUTED,
    );
}
