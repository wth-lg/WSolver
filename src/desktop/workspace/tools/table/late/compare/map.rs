use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in super::super) enum Layer {
    #[default]
    First,
    Second,
    Pool,
}

impl Layer {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        charts: [&Chart; 2],
        selected: &mut usize,
        focus: bool,
    ) {
        let mut picked = false;
        let w = r.width() / 3.;
        for (j, (layer, name)) in [
            (Self::First, "First strategy"),
            (Self::Second, "Second strategy"),
            (Self::Pool, "Drill pool"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(r.left() + j as f32 * w, r.top() - 4., w, 37.);
            let tab = hit(ui, b, ("late map", name));
            if tab.clicked() {
                *self = layer;
                picked = true;
                ui.ctx().request_discard("Select a hand map");
            }
            let color = nav_tab(ui, &tab, name, *self == layer);
            ui.painter().text(
                b.center() - vec2(0., 2.),
                Align2::CENTER_CENTER,
                name,
                bold(if w < 140. { 13. } else { 15. }),
                color,
            );
        }
        let area = r.with_min_y(r.top() + 43.).with_max_y(r.bottom() - 46.);
        let c = if *self == Self::Second {
            charts[1]
        } else {
            charts[0]
        };
        let pool = (*self == Self::Pool)
            .then(|| std::array::from_fn(|i| qualifies(charts.map(|c| c.practice_check(i)))));
        chart::grid(ui, area, c, selected, focus || picked, pool.as_ref());
        let text = if let Some(eligible) = pool {
            let n = eligible.iter().filter(|&&s| s).count();
            if n == 0 {
                "0 of 169 hands pass in both runs here. Try another decision or compare the estimates.".to_owned()
            } else {
                format!(
                    "{n} of 169 hand classes qualify here. Underlined hands can appear in practice. Browse with the arrow keys."
                )
            }
        } else {
            let which = if *self == Self::First {
                "first"
            } else {
                "second"
            };
            format!(
                "Bars show how often the {which} run folds, calls or raises. Use the arrow keys to compare another hand."
            )
        };
        let legend = r.with_min_y(r.bottom() - 36.);
        paragraph(ui, legend, &text, MUTED);
        readout(ui, legend, "map legend", || text.clone());
    }
}
