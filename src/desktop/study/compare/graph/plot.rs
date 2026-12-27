use super::*;

impl Chart {
    fn cursor(&mut self, ui: &Ui, plot: Rect) -> Pin {
        let response = ui
            .interact(
                plot.expand(5.),
                ui.make_persistent_id("percentile"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::Crosshair);
        response
            .widget_info(|| WidgetInfo::slider(true, self.pin.fraction * 100., "Deal percentile"));
        let (key, moved) = ui.input(|i| {
            let step = (self.pin.fraction * 100.).round();
            let key = if i.key_pressed(Key::Home) {
                Some(0.)
            } else if i.key_pressed(Key::End) {
                Some(1.)
            } else if i.key_pressed(Key::ArrowLeft) {
                Some((step - 1.).max(0.) / 100.)
            } else if i.key_pressed(Key::ArrowRight) {
                Some((step + 1.).min(100.) / 100.)
            } else {
                None
            };
            (
                key,
                i.events.iter().any(|e| matches!(e, Event::PointerMoved(_))),
            )
        });
        if let Some(x) = key {
            self.pin = Pin::at(&self.curves, x);
            self.preview = None;
            self.reveal = true;
        } else if let Some(pos) = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
        {
            let x = f64::from(((pos.x - plot.left()) / plot.width()).clamp(0., 1.));
            if response.clicked() || response.dragged() {
                self.pin = Pin::at(&self.curves, x);
                self.preview = None;
                self.reveal = true;
            } else if moved {
                self.preview = Some(Pin::at(&self.curves, x));
            }
        } else {
            self.preview = None;
        }
        self.preview.unwrap_or(self.pin)
    }

    pub(super) fn plot(&mut self, ui: &Ui, p: Pos2) {
        let plot = rect(p.x + 46., p.y + 123., 433., 186.);
        let pin = self.cursor(ui, plot);
        let draw = ui.painter();
        heading(ui, p + vec2(0., 94.), "Showdown equity", 18., TEXT);
        for (s, c) in self.curves.iter().enumerate() {
            let start = p + vec2(215. + s as f32 * 154., 94.);
            stroke(ui, s, vec![start, start + vec2(26., 0.)]);
            heading(
                ui,
                start + vec2(34., 0.),
                format!("{}  {}", SEAT[s], equity(c.overall)),
                16.,
                COLOR[s],
            );
        }
        draw.rect_filled(plot, 3, WELL);
        let y = |e: f64| plot.bottom() - plot.height() * e as f32;
        let x = |f: f64| plot.left() + plot.width() * f as f32;
        for k in 0..=4 {
            let f = f64::from(k) / 4.;
            let tick = format!("{}%", 25 * k);
            draw.hline(plot.x_range(), y(f), Stroke::new(1., LINE));
            draw.vline(x(f), plot.y_range(), Stroke::new(1., LINE));
            right(ui, pos2(plot.left() - 8., y(f)), &tick, 13., MUTED);
            draw.text(
                pos2(x(f), plot.bottom() + 15.),
                Align2::CENTER_CENTER,
                tick,
                FontId::proportional(13.),
                MUTED,
            );
        }
        label(ui, p + vec2(26., 351.), "Weakest", 13., MUTED);
        right(ui, p + vec2(511., 351.), "Strongest", 13., MUTED);
        draw.text(
            p + vec2(262., 351.),
            Align2::CENTER_CENTER,
            "Cumulative deal share",
            bold(14.),
            TEXT,
        );
        let ends = self
            .curves
            .each_ref()
            .map(|c| y(c.points.last().unwrap().outcome.equity()));
        let close = (ends[0] - ends[1]).abs() < 20.;
        for (s, c) in self.curves.iter().enumerate() {
            let mut path = Vec::with_capacity(c.points.len() * 2);
            let mut left = plot.left();
            for point in &c.points {
                let right = x(point.end);
                let level = y(point.outcome.equity());
                path.extend([pos2(left, level), pos2(right, level)]);
                left = right;
            }
            path.dedup();
            stroke(ui, s, path);
            let top = if ends[0] <= ends[1] { 0 } else { 1 };
            let text_y = if close {
                let mid = ((ends[0] + ends[1]) * 0.5).clamp(plot.top() + 9., plot.bottom() - 9.);
                mid + if s == top { -10. } else { 10. }
            } else {
                ends[s]
            };
            draw.line_segment(
                [
                    pos2(plot.right(), ends[s]),
                    pos2(plot.right() + 15., text_y),
                ],
                Stroke::new(1., COLOR[s]),
            );
            heading(ui, pos2(plot.right() + 18., text_y), SEAT[s], 13., COLOR[s]);
        }
        if self.preview.is_some() {
            draw.vline(x(self.pin.fraction), plot.y_range(), Stroke::new(1., MUTED));
        }
        draw.vline(x(pin.fraction), plot.y_range(), Stroke::new(1., TEXT));
        let body = rect(p.x, p.y + 371., 531., 79.);
        draw.rect_filled(body, 9, WELL);
        let title = if self.preview.is_some() {
            "Preview"
        } else {
            "Pinned rank"
        };
        label(ui, body.min + vec2(13., 21.), title, 13., MUTED);
        heading(
            ui,
            body.min + vec2(13., 49.),
            percent(pin.fraction, pin.fraction == 1.),
            17.,
            TEXT,
        );
        for (s, c) in self.curves.iter().enumerate() {
            let point = &c.points[pin.rows[s]];
            let mark = pos2(x(pin.fraction), y(point.outcome.equity()));
            let radius = if s == 0 { 7. } else { 4. };
            draw.circle(mark, radius, COLOR[s], Stroke::new(1., WELL));
            let a = body.min + vec2(111., 21. + s as f32 * 36.);
            heading(ui, a, SEAT[s], 14., COLOR[s]);
            combo(ui, rect(a.x + 38., a.y - 12., 56., 24.), point.cards);
            label(ui, a + vec2(98., 0.), &point.name, 14., TEXT);
            right(
                ui,
                a + vec2(274., 0.),
                format!("{} of deals", percent(point.share, c.points.len() == 1)),
                14.,
                MUTED,
            );
            right(
                ui,
                a + vec2(408., 0.),
                format!("{} equity", equity(point.outcome)),
                14.,
                COLOR[s],
            );
        }
    }
}

// The solid line stays visible through the gaps when the curves coincide.
fn stroke(ui: &Ui, seat: usize, path: Vec<Pos2>) {
    let style = Stroke::new(2.5, COLOR[seat]);
    if seat == 0 {
        ui.painter().add(Shape::line(path, style));
    } else {
        ui.painter()
            .extend(Shape::dashed_line(&path, style, 7., 4.));
    }
}
