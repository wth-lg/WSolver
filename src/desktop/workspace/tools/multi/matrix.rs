use super::*;
use chop_solver::cards::Card;

pub(super) struct Matrix {
    grid: Rect,
    step: Vec2,
}

impl Matrix {
    /// Keep positions and keyboard movement the same before and after a solve.
    pub fn new(ui: &Ui, left: Rect, title: &str, board: &[Card]) -> Self {
        heading(ui, left.left_top() + vec2(0., 14.), title, 21., TEXT);
        let guide = "Suited above pairs  ·  Offsuit below";
        label(ui, left.left_top() + vec2(0., 44.), guide, 14., MUTED);
        for (i, &c) in board.iter().rev().enumerate() {
            card(
                ui,
                rect(left.right() - 36. - i as f32 * 41., left.top(), 36., 49.),
                c,
            );
        }
        readout(ui, left.with_max_y(left.top() + 59.), "map heading", || {
            format!("{title}. Board {}. {guide}", card_names(board))
        });

        let grid = left
            .with_min_y(left.top() + 66.)
            .with_max_y(left.bottom() - 29.);
        Self {
            grid,
            step: (grid.size() + Vec2::splat(2.)) / 13.,
        }
    }

    pub fn area(&self) -> Rect {
        self.grid
    }

    pub fn tile(&self, i: usize) -> Rect {
        Rect::from_min_size(
            self.grid.min + vec2((i % 13) as f32 * self.step.x, (i / 13) as f32 * self.step.y),
            self.step - Vec2::splat(2.),
        )
    }

    pub fn at(&self, p: Pos2) -> Option<usize> {
        if !self.grid.contains(p) {
            return None;
        }
        let pos = (p - self.grid.min) / self.step;
        let i = pos.y as usize * 13 + pos.x as usize;
        self.tile(i).contains(p).then_some(i)
    }

    pub fn navigate(ui: &Ui, selected: &mut usize, present: impl Fn(usize) -> bool) {
        let i = *selected;
        let (row, col) = (i / 13, i % 13);
        use Key::*;
        for key in [
            ArrowUp, ArrowDown, ArrowLeft, ArrowRight, Home, End, PageUp, PageDown,
        ] {
            if !ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                continue;
            }
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
            *selected = match key {
                ArrowUp => row.saturating_sub(1) * 13 + col,
                ArrowDown => (row + 1).min(12) * 13 + col,
                ArrowLeft => row * 13 + col.saturating_sub(1),
                ArrowRight => row * 13 + (col + 1).min(12),
                Home => (0..169).find(|&x| present(x)).unwrap_or(i),
                End => (0..169).rfind(|&x| present(x)).unwrap_or(i),
                PageUp => (0..i).rfind(|&x| present(x)).unwrap_or(i),
                PageDown => (i + 1..169).find(|&x| present(x)).unwrap_or(i),
                _ => unreachable!(),
            };
            break;
        }
    }
}
