//! Study and Equity keep the full draft, even when it is too large to draw.
use super::paint::*;
use eframe::egui::*;

// Fits a full weighted Hold’em range. This bounds layout, not the solver input.
pub(super) const INLINE_BYTES: usize = 32 * 1024;

pub(super) fn input(ui: &mut Ui, r: Rect, name: &str, text: &mut String, multi: bool) -> bool {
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
            text.clear();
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
    let font = FontId::proportional(if multi { 13.5 } else { 15. });
    // TextEdit lays out the edited buffer again in the paste frame. Let it
    // apply selections and keyboard events normally, but skip that large galley.
    let mut layout = |ui: &Ui, buffer: &dyn TextBuffer, width: f32| {
        let value = buffer.as_str();
        let visible = if value.len() > INLINE_BYTES {
            ""
        } else {
            value
        };
        let mut job = if multi {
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
        .id(id)
        .font(font.clone())
        .layouter(&mut layout)
        .frame(Frame::NONE)
        .margin(0)
        .desired_width(area.width())
        .min_size(area.size());
    let response = if multi {
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| ui.add(edit))
            .inner
    } else {
        child.add(edit.align(Align2::LEFT_CENTER))
    };
    if text.len() > INLINE_BYTES {
        response.surrender_focus();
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
    if multi {
        response.on_hover_text(
            "Use commas to separate hands. Add :0.5 to include a hand at half weight.",
        );
    } else if name == "Bet sizes (% of pot)" {
        response.on_hover_text(
            "Enter one or two sizes, like 50, 100. Later streets offer a half-pot bet. No raises.",
        );
    } else if name == "Community cards" {
        response.on_hover_text("Type 3, 4 or 5 cards. Suits are s, h, d or c. Use T for a ten.");
    }
    changed
}
