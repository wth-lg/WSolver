use super::*;

fn combos(n: usize) -> &'static str {
    if n == 1 { "combo" } else { "combos" }
}

impl Exercise {
    pub(super) fn grid(
        &mut self,
        ui: &Ui,
        r: Rect,
        node: &Decision,
        actions: &Actions,
        key: Option<Key>,
    ) {
        let indices = &self.order;
        let count = indices.len();
        let at = indices.iter().position(|&i| i == self.selected).unwrap();
        let grid = r.with_min_y(r.top() + 39.).with_max_y(r.bottom() - 58.);
        let step = grid.size() / 13.;
        let response = ui
            .interact(
                grid,
                ui.make_persistent_id("class grid"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let hover = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
            .filter(|p| grid.contains(*p))
            .map(|p| {
                let d = (p - grid.min) / step;
                (d.y as usize).min(12) * 13 + (d.x as usize).min(12)
            })
            .filter(|&i| !node.cells[i].indices.is_empty());
        let editing = self.costs.is_none();
        if let Some(i) = hover
            && (response.clicked()
                || response.is_pointer_button_down_on()
                || response.secondary_clicked())
        {
            self.selected = i;
            if editing {
                let erase =
                    response.secondary_clicked() || ui.input(|s| s.pointer.secondary_down());
                self.picks[i] = (!erase).then_some(self.brush);
            }
        }
        if key == Some(Key::N) {
            self.selected = indices[(at + 1) % count];
        } else if key == Some(Key::P) {
            self.selected = indices[(at + count - 1) % count];
        } else if editing && key == Some(Key::A) {
            self.picks[self.selected] = Some(self.brush);
        }
        heading(
            ui,
            r.min + vec2(0., 14.),
            format!(
                "{} live {}   ·   {count} {}",
                node.hands.len(),
                combos(node.hands.len()),
                if count == 1 { "class" } else { "classes" }
            ),
            16.,
            TEXT,
        );
        let (caption, color) = if editing {
            let open = indices.iter().filter(|&&i| self.picks[i].is_none());
            let share = open.clone().map(|&i| node.cells[i].deal_share).sum::<f64>();
            let left = open.count();
            if left == 0 {
                ("Complete   ·   S to score".into(), MINT)
            } else {
                (format!("{left} left  ·  {} undecided", reach(share)), GOLD)
            }
        } else {
            ("Your plays  ·  Click to review".into(), MUTED)
        };
        right(ui, r.right_top() + vec2(0., 14.), caption, 14., color);

        for (i, cell) in node.cells.iter().enumerate() {
            let tile = Rect::from_min_size(
                grid.min + vec2((i % 13) as f32, (i / 13) as f32) * step,
                step - Vec2::splat(3.),
            );
            let (bg, ink) = if cell.indices.is_empty() {
                (WELL, rgb(66, 78, 96))
            } else if let Some(play) = self.picks[i] {
                (actions[play.first].1, INK)
            } else {
                (
                    if i % 14 == 0 {
                        rgb(60, 77, 101)
                    } else {
                        rgb(38, 51, 70)
                    },
                    TEXT,
                )
            };
            let p = ui.painter();
            p.rect_filled(tile, 5, bg);
            if let Some(play) = self.picks[i]
                && play.percent < 100
            {
                let split = tile.width() * f32::from(play.percent) / 100.;
                p.with_clip_rect(tile.with_min_x(tile.left() + split))
                    .rect_filled(tile, 5, actions[play.second].1);
            }
            p.text(
                tile.center(),
                Align2::CENTER_CENTER,
                class(i),
                bold((step.y * 0.39).min(15.)),
                ink,
            );
            if self.selected == i {
                outline(ui, tile.shrink(0.5), 5, BG);
            }
            if self.selected == i || hover == Some(i) {
                outline(
                    ui,
                    tile.expand(1.),
                    6,
                    if self.selected == i { TEXT } else { MUTED },
                );
            }
        }
        let i = self.selected;
        let group = &node.cells[i];
        let n = group.indices.len();
        let info = format!(
            "{}   ·   {n} {}   ·   {} of deals",
            class(i),
            combos(n),
            reach(group.deal_share)
        );
        heading(ui, r.left_bottom() - vec2(0., 39.), info, 15., TEXT);
        let choice = self.picks[i].map_or_else(|| "Undecided".into(), |p| p.name(actions));
        label(
            ui,
            r.left_bottom() - vec2(0., 15.),
            format!("Your play   ·   {choice}"),
            14.,
            MUTED,
        );
    }
}
