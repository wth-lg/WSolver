use super::*;

impl Exercise {
    pub(in super::super) fn show(&mut self, ui: &Ui, study: &Study, index: usize) -> bool {
        Modal::new(Id::unique("practice range"))
            .frame(Frame::new().fill(PANEL).inner_margin(20).corner_radius(16))
            .backdrop_color(BG)
            .show(ui.ctx(), |ui| {
                let node = &study.decisions[index];
                let size =
                    (ui.ctx().content_rect().size() - Vec2::splat(72.)).min(vec2(1160., 738.));
                let (_, r) = ui.allocate_space(size);
                header(ui, r, study, node);
                let key = shortcut(ui);
                if button(
                    ui,
                    rect(r.right() - 151., r.top() + 9., 151., 37.),
                    "Back to Practice",
                    None,
                ) || key == Some(Key::Escape)
                {
                    return true;
                }
                if let Some(message) = unavailable(study, node) {
                    let start = r.center() - vec2(215., 55.);
                    heading(ui, start, "Range unavailable", 23., GOLD);
                    paragraph(
                        ui,
                        Rect::from_min_size(start + vec2(0., 24.), vec2(430., 120.)),
                        message,
                        TEXT,
                    );
                    return false;
                }
                let actions: Vec<_> = node
                    .actions
                    .iter()
                    .enumerate()
                    .map(|(i, a)| move_label(a, i))
                    .collect();
                let left = r
                    .with_min_y(r.top() + 81.)
                    .with_max_x(r.left() + r.width() * 0.53);
                let side = r.with_min_y(left.top()).with_min_x(left.right() + 24.);
                self.grid(ui, left, node, &actions, key);
                let mix = self.proposed(node);
                if self.costs.is_some() {
                    self.results(ui, side, node, &actions, &mix);
                    if button(
                        ui,
                        rect(side.left(), side.bottom() - 40., side.width(), 40.),
                        "Retry range",
                        Some(MINT),
                    ) || key == Some(Key::R)
                    {
                        *self = Self::new(node);
                    }
                } else {
                    self.build(ui, side, node, &actions, key, &mix);
                }
                false
            })
            .inner
    }

    fn build(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        node: &Decision,
        actions: &Actions,
        key: Option<Key>,
        mix: &[f64],
    ) {
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(14.), "Build your range", 21., TEXT);
        label(
            ui,
            at(43.),
            "Choose a play, then click or drag across live classes.",
            14.,
            MUTED,
        );
        right(ui, r.right_top() + vec2(0., 14.), "Your mix", 14., MUTED);
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        let step = ((r.height() - 314.) / actions.len() as f32).min(54.);
        let mut y = 67.;
        for (i, (name, color)) in actions.iter().enumerate() {
            let row = Rect::from_min_size(at(y), vec2(r.width() - 150., step - 6.));
            let active = self.brush.first == i;
            if button(
                ui,
                row,
                &format!("{}    {name}", i + 1),
                active.then_some(*color),
            ) || key == Some(keys[i])
            {
                self.brush = Play::pure(i);
            }
            if !active {
                ui.painter()
                    .circle_filled(row.left_center() + vec2(16., 0.), 4., *color);
                let add = row
                    .translate(vec2(row.width() + 8., 0.))
                    .with_max_x(r.right() - 75.);
                let secondary = self.brush.second == i;
                let child = ui.new_child(UiBuilder::new().id_salt(("mix", i)).max_rect(add));
                if button(
                    &child,
                    add,
                    if secondary { "Remove" } else { "+ Mix" },
                    secondary.then_some(*color),
                ) {
                    self.brush = if secondary {
                        Play::pure(self.brush.first)
                    } else {
                        Play {
                            first: self.brush.first,
                            second: i,
                            percent: 50,
                        }
                    };
                }
            }
            right(
                ui,
                pos2(r.right(), row.center().y),
                reach(mix[i]),
                15.,
                TEXT,
            );
            y += step;
        }
        heading(
            ui,
            at(y + 16.),
            format!("Paint   ·   {}", self.brush.name(actions)),
            15.,
            actions[self.brush.first].1,
        );
        if self.brush.percent < 100 {
            let area = rect(r.left(), r.top() + y + 31., r.width(), 32.);
            let mut child = ui.new_child(UiBuilder::new().max_rect(area));
            child.spacing_mut().slider_width = r.width();
            child.add(Slider::new(&mut self.brush.percent, 1..=99).show_value(false));
        } else {
            label(
                ui,
                at(y + 43.),
                "Use + Mix to split a class between two actions.",
                14.,
                MUTED,
            );
        }
        let bottom = r.bottom();
        let width = (r.width() - 10.) / 2.;
        if r.height() - y > 365. {
            let hint = rect(r.left(), bottom - 290., r.width(), 103.);
            ui.painter().rect_filled(hint, 9, WELL);
            heading(
                ui,
                hint.min + vec2(14., 23.),
                "How the grid works",
                15.,
                TEXT,
            );
            label(
                ui,
                hint.min + vec2(14., 49.),
                "A class shares one play across its live combinations.",
                14.,
                MUTED,
            );
            label(
                ui,
                hint.min + vec2(14., 74.),
                "Pairs run diagonally. Suited hands sit above, offsuit below.",
                14.,
                MUTED,
            );
        }
        let mut x = r.left();
        for (&part, (_, color)) in mix.iter().zip(actions) {
            let width = r.width() * part as f32;
            ui.painter()
                .rect_filled(rect(x, bottom - 184., width, 6.), 1, *color);
            x += width;
        }
        if button(
            ui,
            rect(r.left(), bottom - 163., width, 36.),
            "Fill remaining",
            None,
        ) || key == Some(Key::F)
        {
            self.fill();
        }
        if button(
            ui,
            rect(r.right() - width, bottom - 163., width, 36.),
            "Clear all",
            None,
        ) || key == Some(Key::C)
        {
            self.picks.fill(None);
        }
        label(
            ui,
            pos2(r.left(), bottom - 103.),
            "P / N move   ·   A paints   ·   F fills   ·   Right-click erases",
            14.,
            MUTED,
        );
        label(
            ui,
            pos2(r.left(), bottom - 78.),
            "Your mix uses live deals. Session and History stay unchanged.",
            13.,
            MUTED,
        );
        let submit = r.with_min_y(bottom - 49.);
        if self.order.iter().all(|&i| self.picks[i].is_some()) {
            if button(ui, submit, "Score range", Some(MINT)) || key == Some(Key::S) {
                self.submit(node);
            }
        } else {
            ui.painter().rect_filled(submit, 8, WELL);
            ui.painter().text(
                submit.center(),
                Align2::CENTER_CENTER,
                "Fill every live class to score",
                bold(15.),
                MUTED,
            );
        }
    }
}

impl Play {
    pub(super) fn name(self, actions: &Actions) -> String {
        let a = &actions[self.first].0;
        if self.percent == 100 {
            a.clone()
        } else {
            format!(
                "{a} {}%   /   {} {}%",
                self.percent,
                actions[self.second].0,
                100 - self.percent
            )
        }
    }
}

fn header(ui: &Ui, r: Rect, study: &Study, node: &Decision) {
    for (i, &c) in study.board.iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 44., r.top(), 39., 56.), c);
    }
    let x = r.left() + study.board.len() as f32 * 44. + 15.;
    let price = node
        .actions
        .iter()
        .find(|a| a.kind == Kind::Call)
        .map_or_else(
            || "Free to check".into(),
            |a| format!("{} bb to call", display_chips(a.amount)),
        );
    heading(
        ui,
        pos2(x, r.top() + 13.),
        format!(
            "Range exercise   ·   {}   ·   {}",
            ["Flop", "Turn", "River"][study.board.len() - 3],
            node.position
        ),
        21.,
        TEXT,
    );
    label(
        ui,
        pos2(x, r.top() + 43.),
        format!("{}   ·   {price}", node.amounts()),
        15.,
        MUTED,
    );
    ui.painter()
        .hline(r.x_range(), r.top() + 69., Stroke::new(1., LINE));
}

impl Exercise {
    fn results(&mut self, ui: &Ui, r: Rect, node: &Decision, actions: &Actions, mix: &[f64]) {
        let costs = self.costs.as_ref().unwrap();
        let at = |y| r.min + vec2(0., y);
        let total = costs.iter().sum::<f64>();
        heading(
            ui,
            at(15.),
            format!("Range cost   {} bb", bb(total)),
            23.,
            TEXT,
        );
        label(
            ui,
            at(46.),
            "Compared with the best reported action for each exact hand.",
            14.,
            MUTED,
        );
        label(
            ui,
            at(68.),
            "Only this decision changes. The opponent’s strategy is fixed.",
            14.,
            MUTED,
        );
        let i = self.selected;
        let cell = &node.cells[i];
        let play = self.picks[i].unwrap();
        let x = |col: f32| r.right() - 82. - (3. - col) * r.width() * 0.13;
        let p = ui.painter();
        for (col, title) in [
            (0., "All deals".into()),
            (2.7, format!("{} only", class(i))),
        ] {
            p.text(
                pos2(x(col + 0.10), r.top() + 103.),
                Align2::CENTER_CENTER,
                title,
                bold(16.),
                if col == 0. { TEXT } else { MINT },
            );
        }
        label(ui, at(129.), "Action", 14., MUTED);
        right(ui, r.right_top() + vec2(0., 129.), "Loss (bb)", 14., MUTED);
        for col in 0..4 {
            right(
                ui,
                pos2(x(col as f32), r.top() + 129.),
                if col % 2 == 0 { "You" } else { "Solver" },
                14.,
                MUTED,
            );
        }
        let step = ((r.height() - 364.) / actions.len() as f32).min(41.);
        for (a, (name, color)) in actions.iter().enumerate() {
            let pos = at(145. + step * (a as f32 + 0.5));
            p.hline(r.x_range(), pos.y - step * 0.5, Stroke::new(1., LINE));
            p.text(
                pos,
                Align2::LEFT_CENTER,
                name,
                fit(ui, name, 14., x(0.) - r.left() - 51.),
                *color,
            );
            let loss = bb(cost(node, i, a) / cell.deal_share);
            p.text(
                pos2(r.right(), pos.y),
                Align2::RIGHT_CENTER,
                &loss,
                fit(ui, &loss, 14., 76.),
                TEXT,
            );
            let proposed = play
                .weights()
                .into_iter()
                .find(|w| w.0 == a)
                .map_or(0., |w| w.1);
            for (col, v) in [mix[a], node.mix[a], proposed, cell.mix[a]]
                .into_iter()
                .enumerate()
            {
                right(
                    ui,
                    pos2(x(col as f32), pos.y),
                    reach(v),
                    14.,
                    if col < 2 { TEXT } else { MINT },
                );
            }
        }
        let rank = self.order.iter().position(|&s| s == i).unwrap();
        let y = r.bottom() - 190.;
        heading(
            ui,
            pos2(r.left(), y),
            format!("Cost rank   ·   {} of {}", rank + 1, self.order.len()),
            16.,
            TEXT,
        );
        if self.order.len() > 1 {
            for (offset, name, delta) in
                [(185., "Previous", self.order.len() - 1), (88., "Next", 1)]
            {
                if button(ui, rect(r.right() - offset, y - 17., 88., 34.), name, None) {
                    self.selected = self.order[(rank + delta) % self.order.len()];
                }
            }
        }
        let cost = costs[i];
        label(
            ui,
            pos2(r.left(), y + 39.),
            format!("{} adds {} bb to the range cost.", class(i), bb(cost)),
            16.,
            GOLD,
        );
        label(
            ui,
            pos2(r.left(), y + 65.),
            format!(
                "Within {} the average loss is {} bb.",
                class(i),
                bb(cost / cell.deal_share)
            ),
            14.,
            TEXT,
        );
        label(
            ui,
            pos2(r.left(), y + 93.),
            "Loss shows the cost of always taking that action in this class.",
            14.,
            MUTED,
        );
        label(
            ui,
            pos2(r.left(), y + 116.),
            "Different mixes can have nearly the same expected value.",
            14.,
            MUTED,
        );
    }
}
