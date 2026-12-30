//! Study and Equity keep the full draft, even when it is too large to draw.
mod hand_query;
mod weights;
pub(super) use hand_query::{HandQuery, card_tokens};

use super::{
    editor::Editor,
    model::Setup,
    paint::*,
    range::{RangeEditor, Seat},
};
use eframe::egui::*;
pub(super) use weights::Weights;

// Fits a full weighted Hold’em range. This bounds layout, not the solver input.
pub(super) const INLINE_BYTES: usize = 32 * 1024;

// Both pages open the same modal, which previews a parsed range each frame.
pub(super) fn range_editor(ui: &Ui, end: Pos2, seat: Seat, setup: &mut Setup) -> Option<Editor> {
    if seat.text(setup).len() > INLINE_BYTES || !editor_link(ui, end, "Paint range", seat.label()) {
        return None;
    }
    ui.data_mut(|d| d.remove::<bool>(Id::unique("range paste rejected")));
    Some(Editor::Range(Box::new(RangeEditor::new(seat, setup))))
}

pub(super) fn input(ui: &mut Ui, r: Rect, name: &str, text: &mut String, multi: bool) -> bool {
    edit(
        ui,
        r,
        name,
        text,
        if multi { Input::Multi } else { Input::Single },
    )
}

/// Keep keyboard focus and undo history keyed to a stable ID even when
/// the spoken label changes with the current game or street.
pub(super) fn named_input(
    ui: &mut Ui,
    r: Rect,
    key: &str,
    label: &str,
    text: &mut String,
    multi: bool,
) -> bool {
    let changed = input(ui, r, key, text, multi);
    let id = ui.make_persistent_id(key);
    if ui.ctx().has_accesskit_node(id) {
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_label(label));
    }
    changed
}

pub(super) fn document(ui: &mut Ui, r: Rect, name: &str, text: &mut String) -> bool {
    let changed = edit(ui, r, name, text, Input::Document);
    let id = ui.make_persistent_id(name);
    if ui.ctx().has_accesskit_node(id) {
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_label(name));
    }
    changed
}

pub(super) fn range_document(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    text: &mut String,
    first: bool,
) -> bool {
    edit(ui, r, name, text, Input::Weights { first })
}

enum Input {
    Document,
    Single,
    Multi,
    Weights { first: bool },
}

fn edit(ui: &mut Ui, r: Rect, name: &str, text: &mut String, mode: Input) -> bool {
    let multi = !matches!(mode, Input::Single);
    let id = ui.make_persistent_id(name);
    ui.painter().rect_filled(r, 7, WELL);
    if text.len() > INLINE_BYTES {
        let child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
        let y = r.center().y;
        let width = ((r.width() - 12.) / 2.).min(54.);
        if r.width() > 210. {
            label(
                &child,
                pos2(r.left() + 8., y),
                format!("{} bytes", text.len()),
                13.,
                MUTED,
            );
        }
        if button(
            &child,
            rect(r.right() - 2. * width - 8., y - 13., width, 26.),
            "Copy",
            None,
        ) {
            ui.ctx().copy_text(text.clone());
        }
        if button(
            &child,
            rect(r.right() - width - 4., y - 13., width, 26.),
            "Clear",
            None,
        ) {
            *text = String::new();
            return true;
        }
        return false;
    }
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r.shrink2(vec2(8., 5.))),
    );
    child.shrink_clip_rect(r.shrink(3.));
    let area = child.max_rect();
    let font = match mode {
        Input::Weights { .. } => FontId::monospace(15.),
        Input::Document => FontId::monospace(13.5),
        Input::Multi => FontId::proportional(13.5),
        Input::Single => FontId::proportional(15.),
    };
    // TextEdit lays out the edited buffer again in the paste frame. Let it
    // apply selections and keyboard events normally, but skip that large galley.
    let mut layout = |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
        let value = buffer.as_str();
        let visible = if value.len() > INLINE_BYTES {
            ""
        } else {
            value
        };
        let mut job = if matches!(mode, Input::Weights { .. }) {
            weights::layout(ui, visible, &font, width)
        } else if multi {
            text::LayoutJob::simple(visible.into(), font.clone(), TEXT, width)
        } else {
            text::LayoutJob::simple_singleline(visible.into(), font.clone(), TEXT)
        };
        job.keep_trailing_whitespace = true;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let edit = if multi {
        TextEdit::multiline(text).desired_rows(1)
    } else {
        TextEdit::singleline(text)
    };
    let edit = edit
        .cursor_at_end(!matches!(mode, Input::Weights { .. }))
        .id(id)
        .font(font.clone())
        .layouter(&mut layout)
        .frame(Frame::NONE)
        .margin(0)
        .desired_width(area.width())
        .min_size(area.size());
    let response = if multi {
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if let Input::Weights { first } = mode {
            if first {
                TextEdit::store_state(ui.ctx(), id, Default::default());
                ui.memory_mut(|m| m.request_focus(id));
                scroll = scroll.vertical_scroll_offset(0.);
            }
            ui.ctx()
                .accesskit_node_builder(id, |node| node.set_label(name));
        }
        scroll.show(&mut child, |ui| ui.add(edit)).inner
    } else {
        child.add(edit.align(Align2::LEFT_CENTER))
    };
    if text.len() > INLINE_BYTES {
        response.surrender_focus();
        TextEdit::store_state(ui.ctx(), id, Default::default());
        ui.ctx().request_discard("Show large input controls");
    }
    let color = if response.has_focus() {
        MINT
    } else if response.hovered() {
        MUTED
    } else {
        LINE
    };
    outline(ui, r, 7, color);
    let changed = response.changed();
    // The painter parses its draft and lays out the parser's error every
    // frame. Keep a rejected paste out of both the preview and Apply.
    if name == "Range text" {
        let warning = Id::unique("range paste rejected");
        if changed
            && text.len() > INLINE_BYTES
            && (text.len() > wsolver::MAX_INPUT_BYTES
                || chop_solver::range::parse_range(text, &[]).is_err())
        {
            *text = String::new();
            ui.data_mut(|d| d.insert_temp(warning, true));
        } else if !text.is_empty() {
            ui.data_mut(|d| d.remove::<bool>(warning));
        } else if ui.data(|d| d.get_temp::<bool>(warning).is_some()) {
            paragraph(
                ui,
                r.shrink(9.),
                "Paste rejected. Check the hands and weights and use at most 1 MiB. Cancel to keep the original range.",
                CORAL,
            );
        }
    }

    if matches!(mode, Input::Multi) {
        response.on_hover_text(
            "Use commas to separate hands. Add :0.5 to include a hand at half weight.",
        );
    } else if name == "Bet sizes (% of pot)" {
        response.on_hover_text(
            "Simple sizes apply to both seats. Enter one or two percentages, like 50, 100. Later streets use 50%. Open Advanced sizes for raises and separate menus.",
        );
    } else if name == "Community cards" {
        response.on_hover_text("Type 3, 4 or 5 cards. Suits are s, h, d or c. Use T for a ten.");
    }
    changed
}
