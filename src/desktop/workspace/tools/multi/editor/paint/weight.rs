use super::*;

impl Draft {
    pub(super) fn choose_weight(&mut self, ui: &mut Ui, r: Rect) {
        let line = rect(r.left(), r.top() + 41., r.width(), 30.);
        let track = line.with_min_x(r.left() + 107.).with_max_x(r.right() - 62.);
        heading(ui, line.left_center(), "Hand weight", 15., MUTED);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("hand weight")
                .max_rect(track)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().slider_width = track.width();
        child.spacing_mut().interact_size.y = 24.;
        child.visuals_mut().selection.bg_fill = MINT;
        let slider = child.add(
            Slider::new(&mut self.brush, 0..=100)
                .show_value(false)
                .smart_aim(false)
                .trailing_fill(true),
        );
        ui.ctx()
            .accesskit_node_builder(slider.id, |n| n.set_label("Hand weight"));
        if slider.has_focus() {
            outline(ui, track.expand(2.), 6, TEXT);
        }
        right(
            ui,
            line.right_center(),
            format!("{}%", self.brush),
            17.,
            if self.brush == 0 { CORAL } else { MINT },
        );
        let width = (r.width() - 24.) / 5.;
        for (i, p) in [0, 25, 50, 75, 100].into_iter().enumerate() {
            let b = rect(
                r.left() + i as f32 * (width + 6.),
                r.top() + 79.,
                width,
                38.,
            );
            let selected = p == self.brush;
            let title = if p == 0 {
                "Erase".into()
            } else {
                format!("{p}%")
            };
            let res = button_response(
                ui,
                b,
                &title,
                selected.then_some(if p == 0 { CORAL } else { MINT }),
            );
            res.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, selected, format!("Paint {title}"))
            });
            ui.ctx()
                .accesskit_node_builder(res.id, |n| n.set_selected(selected));
            if res.clicked() {
                self.brush = p;
            }
        }
    }
}

pub(super) fn summary(total: f64, possible: usize, population: &str) -> String {
    let displayed = |n: f64, max: f64| {
        if n > 0. && n < 0.01 {
            "<0.01".into()
        } else if n < max && n > max - 0.01 {
            format!(">{:.2}", max - 0.01)
        } else {
            format!("{n:.2}")
        }
    };
    let w = displayed(total, possible as f64);
    let share = displayed(100. * total / possible as f64, 100.);
    format!("{w} weighted   ·   {share}% of {population}")
}

pub(super) fn percent(w: f32) -> String {
    let p = f64::from(w) * 100.;
    if w > 0. && p < 0.001 {
        "<0.001%".into()
    } else if w < 1. && p > 99.999 {
        ">99.999%".into()
    } else {
        let s = format!("{p:.3}");
        format!("{}%", s.trim_end_matches('0').trim_end_matches('.'))
    }
}
