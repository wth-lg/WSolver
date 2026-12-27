use super::*;

// A log1p axis includes zero. The gap scale bends at the target, the
// horizontal scale at one round or the earliest positive measurement.
struct Scale {
    max: f64,
    unit: f64,
    start: f32,
    end: f32,
}

impl Scale {
    fn at(&self, value: f64) -> f32 {
        let log = |v: f64| (v / self.unit).ln_1p();
        lerp(self.start..=self.end, (log(value) / log(self.max)) as f32)
    }

    fn ticks(&self, mut tick: f64, spacing: f32, mut draw: impl FnMut(f32, f64)) {
        draw(self.start, 0.);
        draw(self.end, self.max);
        let mut previous = self.start;
        while tick < self.max {
            let pos = self.at(tick);
            if (pos - previous).abs() > spacing && (pos - self.end).abs() > spacing {
                draw(pos, tick);
                previous = pos;
            }
            tick *= 10.;
        }
    }
}

fn tick(v: f64) -> String {
    if v.fract() == 0. && v <= 100_000. {
        format!("{v:.0}")
    } else if !(0.01..1000.).contains(&v) {
        format!("{v:.2e}")
    } else {
        let digits = (2. - v.log10().floor()).max(2.) as usize;
        format!("{v:.digits$}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

pub(super) struct Pick {
    pub run: usize,
    pub check: Progress,
    pub clicked: bool,
}

pub(super) fn draw(ui: &Ui, r: Rect, lab: &Lab, selection: Option<&Inspector>) -> Option<Pick> {
    let elapsed = selection.is_some_and(|s| s.elapsed);
    let points = lab.trace.runs.iter().flat_map(|run| &run.points);
    let value = |p: &Progress| {
        if elapsed {
            p.seconds * 1000.
        } else {
            f64::from(p.iterations)
        }
    };
    let goal = f64::from(lab.trace.target);
    let area = rect(
        r.left() + 75.,
        r.top() + 12.,
        r.width() - 110.,
        r.height() - 39.,
    );
    let first = points
        .clone()
        .map(value)
        .filter(|&x| x > 0.)
        .reduce(f64::min)
        .unwrap_or(1.);
    let x = Scale {
        max: points.clone().map(value).fold(first, f64::max),
        unit: first,
        start: area.left(),
        end: area.right(),
    };
    let y = Scale {
        max: points.map(|p| p.exploitability_pct).fold(goal, f64::max),
        unit: goal,
        start: area.bottom(),
        end: area.top(),
    };
    let p = ui.painter();
    p.rect_filled(r, 8, WELL);
    let decade = |v: f64| 10f64.powf(v.log10().floor());
    x.ticks(
        if elapsed { decade(first) / 10. } else { 1. },
        67.,
        |at, v| {
            p.vline(at, area.y_range(), Stroke::new(1., LINE));
            p.text(
                pos2(at, area.bottom() + 14.),
                Align2::CENTER_CENTER,
                tick(v),
                bold(12.),
                MUTED,
            );
        },
    );
    y.ticks(decade(goal) / 10., 27., |at, v| {
        p.hline(area.x_range(), at, Stroke::new(1., LINE));
        right(
            ui,
            pos2(area.left() - 9., at),
            format!("{}%", tick(v)),
            12.,
            MUTED,
        );
    });
    let target = y.at(goal);
    p.extend(Shape::dashed_line(
        &[pos2(area.left(), target), pos2(area.right(), target)],
        Stroke::new(1.5, GOLD),
        6.,
        4.,
    ));

    let response = hit(ui, r, "lab checkpoints");
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());
    let mut distance = f32::INFINITY;
    let mut nearest = None;
    let mut highlight = None;
    for (i, run) in lab.trace.runs.iter().enumerate() {
        let ink = COLORS[i];
        let thick = i == 0 && lab.view == View::Methods;
        let mut previous = None;
        for check in &run.points {
            let point = pos2(x.at(value(check)), y.at(check.exploitability_pct));
            if let Some(last) = previous {
                p.line_segment([last, point], Stroke::new(if thick { 4. } else { 2. }, ink));
            }
            if selection.is_some() {
                p.circle_filled(point, if thick { 3.5 } else { 2.5 }, ink);
            }
            if let Some(mouse) = pointer {
                let d = mouse.distance_sq(point);
                if d < distance || d == distance && selection.is_some_and(|s| s.run == i) {
                    nearest = Some((i, check, point));
                    distance = d;
                }
            }
            if highlight.is_none()
                && selection
                    .is_some_and(|s| s.run == i && s.round.is_some_and(|n| n <= check.iterations))
            {
                highlight = Some(point);
            }
            previous = Some(point);
        }
        if let Some(end) = previous {
            let radius = if thick { 7. } else { 4.5 };
            p.circle_filled(end, radius, ink);
            p.circle_filled(end, radius - 2., WELL);
            if selection.is_some_and(|s| s.run == i && s.round.is_none()) {
                highlight = Some(end);
            }
        }
    }
    if let Some(pos) = highlight {
        p.circle_stroke(pos, 9., Stroke::new(2., TEXT));
    }
    let (i, check, point) = nearest?;
    p.circle_filled(point, 4., TEXT);
    Some(Pick {
        run: i,
        check: *check,
        clicked: response.clicked(),
    })
}
