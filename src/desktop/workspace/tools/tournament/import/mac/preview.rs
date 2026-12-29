//! Reuse the original texture for one larger look at the focused amount.
use super::*;
use icm::sheet::layout::Band;

pub(super) struct Crop {
    texture: TextureHandle,
    rows: Vec<(String, Band)>,
    selected: usize,
    focus: bool,
}

impl Crop {
    pub(super) fn new(ctx: &Context, image: ColorImage, sheet: &Sheet, bands: Vec<Band>) -> Self {
        let rows = sheet
            .rows()
            .iter()
            .map(|row| review::amount_label(sheet.kind(), row))
            .zip(bands)
            .collect();
        Self {
            texture: ctx.load_texture("Tournament source", image, TextureOptions::LINEAR),
            rows,
            selected: 0,
            focus: false,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect) {
        let note =
            "Click a row or Tab through the amounts. Check every number against the full image.";
        let help = r.with_max_y(r.top() + 45.);
        paragraph(ui, help, note, TEXT);
        readout(ui, help, "image warning", || note.into());
        let detail = r.with_min_y(r.bottom() - 108.);
        let area = r
            .with_min_y(help.bottom() + 5.)
            .with_max_y(detail.top() - 12.);
        let full = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
        let image = self.draw(ui, area, full);
        // TextEdit releases focus on an outside click. Request the editor
        // on the next frame after the pointer event has cleared.
        if self.focus && !ui.input(|i| i.pointer.any_click()) {
            self.focus = false;
            if ui.is_enabled()
                && let Some((name, _)) = self.rows.get(self.selected)
            {
                call::go(ui, name);
            }
        }
        // One keyboard stop per actual edit, even on a ten-seat table.
        if let Some(i) = self
            .rows
            .iter()
            .position(|(name, _)| ui.memory(|m| m.has_focus(ui.make_persistent_id(name))))
        {
            self.selected = i;
        }
        for (i, (_, b)) in self.rows.iter().enumerate() {
            let strip = row_rect(image, b);
            let pick = ui
                .interact(strip, ui.make_persistent_id(("crop", i)), Sense::CLICK)
                .on_hover_cursor(CursorIcon::PointingHand);
            if pick.clicked() {
                self.selected = i;
                self.focus = true;
                ui.ctx().request_repaint();
            }
            let mark = strip
                .with_max_x(strip.left() - 3.)
                .with_min_x(strip.left() - 7.);
            ui.painter()
                .rect_filled(mark, 2, if b.confidence < 0.8 { GOLD } else { BLUE });
        }
        let Some((name, band)) = self.rows.get(self.selected) else {
            return;
        };
        let strip = row_rect(image, band);
        outline(ui, strip.expand(1.), 3, INK);
        outline(ui, strip.expand(3.), 4, MINT);

        let at = detail.left_top() + vec2(0., 10.);
        heading(ui, at, format!("{name} · Original"), 16., MINT);
        let weak = band.confidence < 0.8;
        let status = if weak {
            "Check closely"
        } else {
            "Image detail"
        };
        right(
            ui,
            detail.right_top() + vec2(0., 10.),
            status,
            14.,
            if weak { GOLD } else { MUTED },
        );
        let value = detail.with_min_y(detail.top() + 28.);
        ui.painter().rect_filled(value, 7, WELL);
        let size = self.texture.resolution_vec2();
        let [left, right] = band.amount;
        // Leave context for a digit or separator the recognizer missed.
        let h = ((band.bottom - band.top) * size.y).max(1.);
        let uv = Rect::from_min_max(pos2(left, band.top), pos2(right, band.bottom))
            .expand2(vec2(1.5 * h / size.x, 0.3 * h / size.y))
            .intersect(full);
        self.draw(ui, value.shrink(4.), uv);
        readout(ui, detail, "image detail", || {
            format!("Showing {name}. {status}. Compare to the source before applying.")
        });
    }

    fn draw(&self, ui: &Ui, area: Rect, uv: Rect) -> Rect {
        let size = self.texture.resolution_vec2() * uv.size();
        let fit = (area.width() / size.x).min(area.height() / size.y);
        let dst = Rect::from_center_size(area.center(), size * fit);
        ui.painter()
            .image(self.texture.id(), dst, uv, Color32::WHITE);
        dst
    }
}

fn row_rect(image: Rect, b: &Band) -> Rect {
    image
        .with_min_y(image.top() + b.top * image.height())
        .with_max_y(image.top() + b.bottom * image.height())
}
