use super::{
    field,
    model::{Setup, class, class_index},
    paint::*,
};
use chop_solver::{
    cards::{Card, parse_board},
    range::parse_range,
};
use eframe::egui::*;

#[derive(Clone, Copy)]
pub enum Seat {
    First,
    Second,
}

impl Seat {
    pub fn label(self) -> &'static str {
        match self {
            Self::First => "Out of position · first",
            Self::Second => "In position · second",
        }
    }

    pub fn text(self, setup: &mut Setup) -> &mut String {
        match self {
            Self::First => &mut setup.oop,
            Self::Second => &mut setup.ip,
        }
    }
}

pub struct RangeEditor {
    seat: Seat,
    text: String,
    brush: u8,
    last: Option<usize>,
    board: Vec<Card>,
    possible: [u8; 169],
}

#[derive(Default, Clone, Copy)]
struct Count {
    live: u8,
    weight: f32,
}

impl RangeEditor {
    pub fn new(seat: Seat, setup: &mut Setup) -> Self {
        let board = parse_board(&setup.board).unwrap_or_default();
        let mut possible = [0; 169];
        for a in 0..52 {
            for b in 0..a {
                if !board.contains(&a) && !board.contains(&b) {
                    possible[class_index([a, b])] += 1;
                }
            }
        }
        Self {
            seat,
            text: seat.text(setup).clone(),
            brush: 100,
            last: None,
            board,
            possible,
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
    }

    pub fn apply(&mut self, setup: &mut Setup) {
        let source = self.seat.text(setup);
        // Compare before blockers so a later board change can reveal edited combos.
        if parse_range(source, &[]) != parse_range(&self.text, &[]) {
            *source = std::mem::take(&mut self.text);
        }
    }

    fn paint(&mut self, cell: usize, percent: u8) {
        if self.possible[cell] == 0 {
            return;
        }
        let name = class(cell);
        // The parser gives the last matching token priority. Keep all other
        // tokens verbatim, including exact suits and the user's decimal precision.
        let mut next = self
            .text
            .split(',')
            .filter(|token| {
                token
                    .split_once(':')
                    .map_or(*token, |(hand, _)| hand)
                    .trim()
                    != name
            })
            .collect::<Vec<_>>()
            .join(",");
        if percent != 0
            || parse_range(&next, &[])
                .is_ok_and(|hands| hands.iter().any(|h| class_index(h.cards) == cell))
        {
            if !next.trim().is_empty() && !next.trim_end().ends_with(',') {
                next.push(',');
            }
            next.push_str(&name);
            if percent != 100 {
                next.push(':');
                next.push_str(&(percent as f32 / 100.).to_string());
            }
        }
        self.text = next;
    }

    fn stroke(&mut self, to: usize, percent: u8) {
        let from = self.last.replace(to).unwrap_or(to);
        let (x, y) = ((from % 13) as i32, (from / 13) as i32);
        let (dx, dy) = ((to % 13) as i32 - x, (to / 13) as i32 - y);
        let steps = dx.abs().max(dy.abs()).max(1);
        for step in 1..=steps {
            let fraction = step as f32 / steps as f32;
            let row = y + (dy as f32 * fraction).round() as i32;
            let col = x + (dx as f32 * fraction).round() as i32;
            self.paint((row * 13 + col) as usize, percent);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 15.), "Starting range", 24., TEXT);
        heading(ui, pos2(x + 185., y + 16.), self.seat.label(), 15., MINT);
        label(
            ui,
            pos2(x, y + 46.),
            "Pairs on the diagonal. Above it, s = same suit. Below it, o = different suits.",
            14.,
            MUTED,
        );
        self.tools(ui, r.with_min_x(x + 483.));
        let grid = rect(x, y + 68., 455., 455.);
        let footer = pos2(x + 123., r.bottom() - 19.);
        let combos = match parse_range(&self.text, &self.board) {
            Ok(combos) => combos,
            Err(message) => {
                ui.painter().rect_filled(grid, 12, WELL);
                heading(
                    ui,
                    grid.left_center() + vec2(26., -55.),
                    "Check your range text",
                    19.,
                    CORAL,
                );
                paragraph(
                    ui,
                    grid.shrink(26.).with_min_y(grid.center().y - 23.),
                    message,
                    MUTED,
                );
                return false;
            }
        };
        let mut cells = [Count::default(); 169];
        let mut weight = 0.;
        for hand in &combos {
            let count = &mut cells[class_index(hand.cards)];
            count.live += 1;
            count.weight += hand.weight;
            weight += hand.weight;
        }
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            format!("{} live combos   ·   {weight:.2} weighted", combos.len()),
            15.,
            TEXT,
        );
        let response = ui
            .interact(
                grid,
                ui.make_persistent_id("paint hands"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::Crosshair);
        let hover = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|p| grid.contains(*p))
            .map(|p| {
                let d = (p - grid.min) / 35.;
                (d.y as usize).min(12) * 13 + (d.x as usize).min(12)
            });
        // A fast stroke can move and release between consecutive frames.
        let ending = self.last.is_some() && ui.input(|s| s.pointer.any_released());
        if let Some(i) = hover
            && self.last != Some(i)
            && (response.is_pointer_button_down_on()
                || response.clicked()
                || response.secondary_clicked()
                || ending)
        {
            let erase = ui.input(|s| s.pointer.secondary_down() || s.pointer.secondary_released());
            self.stroke(i, if erase { 0 } else { self.brush });
            ui.ctx().request_repaint();
        }
        if hover.is_none() || !response.is_pointer_button_down_on() {
            self.last = None;
        }
        for (i, count) in cells.iter().enumerate() {
            let min = grid.min + vec2((i % 13) as f32 * 35., (i / 13) as f32 * 35.);
            let tile = Rect::from_min_size(min, Vec2::splat(32.));
            let fraction = count.weight / self.possible[i].max(1) as f32;
            let (bg, fg) = if self.possible[i] == 0 {
                (WELL, LINE)
            } else if count.live == 0 {
                (
                    if i % 14 == 0 {
                        rgb(51, 65, 86)
                    } else {
                        rgb(35, 44, 59)
                    },
                    MUTED,
                )
            } else {
                (
                    rgb(28, 75, 78).lerp_to_gamma(MINT, fraction),
                    if fraction >= 0.45 { INK } else { TEXT },
                )
            };
            let p = ui.painter();
            p.rect_filled(tile, 5, bg);
            if fraction > 0. && fraction < 1. {
                p.rect_filled(rect(min.x + 3., min.y + 27., 26. * fraction, 2.), 1, fg);
            }
            p.text(
                tile.center(),
                Align2::CENTER_CENTER,
                class(i),
                bold(13.),
                fg,
            );
            if hover == Some(i) {
                outline(ui, tile.expand(1.), 6, TEXT);
            }
        }
        if let Some(i) = hover {
            let c = cells[i];
            let description = if self.possible[i] == 0 {
                format!("{} is blocked by the board", class(i))
            } else {
                format!(
                    "{}    {} of {} live    ·    {:.2} weighted",
                    class(i),
                    c.live,
                    self.possible[i],
                    c.weight
                )
            };
            heading(ui, footer, description, 14., MINT);
        } else if combos.is_empty() {
            label(
                ui,
                footer,
                "Paint a hand with live combos to apply.",
                14.,
                GOLD,
            );
        } else {
            label(
                ui,
                footer,
                if self.board.is_empty() {
                    "Counts shown before board removal."
                } else {
                    "Counts exclude cards on the board."
                },
                14.,
                MUTED,
            );
        }
        !combos.is_empty()
    }

    fn tools(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        heading(ui, pos2(x, y + 82.), "Paint weight", 17., TEXT);
        right(
            ui,
            pos2(r.right(), y + 82.),
            format!("{}%", self.brush),
            17.,
            MINT,
        );
        let slider = rect(x + 7., y + 101., w - 14., 24.);
        let resp = ui
            .interact(
                slider.expand(6.),
                ui.make_persistent_id("weight"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if let Some(pos) = resp.interact_pointer_pos() {
            self.brush =
                (((pos.x - slider.left()) / slider.width()).clamp(0., 1.) * 100.).round() as u8;
        }
        let p = ui.painter();
        let thumb = slider.left_center() + vec2(slider.width() * self.brush as f32 / 100., 0.);
        p.hline(slider.x_range(), thumb.y, Stroke::new(5., LINE));
        p.hline(slider.left()..=thumb.x, thumb.y, Stroke::new(5., MINT));
        p.circle_filled(thumb, if resp.hovered() { 9. } else { 7. }, TEXT);
        let step = (w + 6.) / 5.;
        for (i, (pct, name)) in [
            (25, "25%"),
            (50, "50%"),
            (75, "75%"),
            (100, "100%"),
            (0, "Erase"),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                rect(x + i as f32 * step, y + 138., step - 6., 32.),
                name,
                (self.brush == pct).then_some(MINT),
            ) {
                self.brush = pct;
            }
        }
        paragraph(
            ui,
            rect(x, y + 180., w, 54.),
            "Click or drag to paint. Right-drag to erase. At 50%, each combo counts as half.",
            MUTED,
        );
        p.hline(r.x_range(), y + 238., Stroke::new(1., LINE));
        heading(ui, pos2(x, y + 266.), "Example ranges", 16., TEXT);
        let step = (w + 8.) / 3.;
        for (i, (name, range)) in [
            ("Tight", "99+,AQ+,KQs"),
            (
                "Wide",
                "22+,A2s+,A8o+,K7s+,KTo+,Q8s+,QTo+,J8s+,JTo,T8s+,97s+,86s+,76s,65s,54s",
            ),
            (
                "All hands",
                "22+,A2+,K2+,Q2+,J2+,T2+,92+,82+,72+,62+,52+,42+,32",
            ),
        ]
        .iter()
        .enumerate()
        {
            if button(
                ui,
                rect(x + step * i as f32, y + 288., step - 8., 33.),
                name,
                None,
            ) {
                self.text = range.to_string();
            }
        }
        field(
            ui,
            rect(x, y + 367., w, 88.),
            "Range text",
            &mut self.text,
            true,
        );
        paragraph(
            ui,
            rect(x, y + 468., w, 60.),
            "Paste a range or name exact cards like AhKh. Use 77:0.5 to include sevens at half weight. Later entries take priority.",
            MUTED,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn painting_preserves_exact_weights_even_on_blocked_combos() {
        let original = "22+, KhKs:0.123456789, QsQc:0.987654321";
        let mut setup = Setup {
            oop: original.into(),
            ..Setup::default()
        };
        let mut draft = RangeEditor::new(Seat::First, &mut setup);
        draft.paint(0, 100);
        draft.apply(&mut setup);
        assert_eq!(setup.oop, original);

        draft.paint(0, 0);
        draft.paint(1, 25);
        draft.apply(&mut setup);
        assert!(setup.oop.starts_with(original));
        assert_eq!(
            parse_range(&setup.oop, &[]).unwrap(),
            parse_range(&format!("{original},AA:0,AKs:0.25"), &[]).unwrap()
        );
    }
}
