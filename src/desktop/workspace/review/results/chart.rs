use super::*;
use data::{Net, Row};

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    rows: &[Row],
    records: &[Record],
    in_bb: &mut bool,
) -> Option<Hit> {
    let p = ui.painter();
    p.rect_filled(r, 10, WELL);
    heading(ui, r.min + vec2(14., 23.), "Running net", 17., TEXT);
    for (i, name) in ["USD", "bb"].into_iter().enumerate() {
        let b = rect(r.right() - 127. + i as f32 * 60., r.top() + 9., 54., 28.);
        if button(ui, b, name, (*in_bb == (i == 1)).then_some(MINT)) {
            *in_bb = i == 1;
        }
    }
    let value = |net: Net| if *in_bb { net.bb } else { net.cents as f64 };
    let amount = |net: Net| {
        if *in_bb {
            format!("{} bb", blinds(net.bb))
        } else {
            usd(net.cents)
        }
    };
    let (mut low, mut high) = (0_f64, 0_f64);
    for row in rows {
        let v = value(row.running);
        low = low.min(v);
        high = high.max(v);
    }
    let tick = |v: f64| if *in_bb { blinds(v) } else { usd(v as i64) };
    let axis = [tick(low), tick(high)]
        .into_iter()
        .map(|text| {
            p.layout_no_wrap(text, FontId::proportional(12.), MUTED)
                .size()
                .x
        })
        .fold(12., f32::max);
    let graph = r
        .with_min_x(r.left() + 24. + axis)
        .with_max_x(r.right() - 20.)
        .with_min_y(r.top() + 55.)
        .with_max_y(r.bottom() - 48.);
    let x = |i: usize| graph.left() + graph.width() * i as f32 / rows.len() as f32;
    let y = |v: f64| {
        if high == low {
            graph.center().y
        } else {
            graph.bottom() - graph.height() * ((v - low) / (high - low)) as f32
        }
    };
    for i in 0..=4 {
        let at = graph.top() + i as f32 * graph.height() / 4.;
        if (at - y(0.)).abs() > 4. {
            p.hline(graph.x_range(), at, Stroke::new(1., PANEL));
        }
    }
    let axis_x = graph.left() - 11.;
    right(ui, pos2(axis_x, y(0.)), "0", 12., MUTED);
    for bound in [low, high] {
        if (y(bound) - y(0.)).abs() >= 17. {
            right(ui, pos2(axis_x, y(bound)), tick(bound), 12., MUTED);
        }
    }
    p.hline(graph.x_range(), y(0.), Stroke::new(1., MUTED));
    let response = hit(ui, graph.expand(8.), "running net");
    let focused = response
        .hover_pos()
        .or_else(|| response.interact_pointer_pos())
        .map(|pos| {
            let fraction = ((pos.x - graph.left()) / graph.width()).clamp(0., 1.);
            (fraction * rows.len() as f32).round().max(1.) as usize - 1
        });
    let selected = focused.unwrap_or(rows.len() - 1);
    let mut previous = pos2(x(0), y(0.));
    p.circle_filled(previous, 3.5, MUTED);
    // Bound drawing work for dense files while keeping peaks in file order.
    let bucket = rows.len().div_ceil(graph.width().max(1.) as usize);
    for (i, chunk) in rows.chunks(bucket).enumerate() {
        let (mut min, mut max) = (0, 0);
        for (j, row) in chunk.iter().enumerate().skip(1) {
            let v = value(row.running);
            if v < value(chunk[min].running) {
                min = j;
            }
            if v > value(chunk[max].running) {
                max = j;
            }
        }
        for j in [min.min(max), min.max(max), chunk.len() - 1] {
            let at = pos2(x(i * bucket + j + 1), y(value(chunk[j].running)));
            if previous != at {
                p.line_segment([previous, at], Stroke::new(2.4, BLUE));
                if rows.len() as f32 * 14. < graph.width() {
                    p.circle_filled(at, 3.5, BLUE);
                }
                previous = at;
            }
        }
    }
    let row = &rows[selected];
    let point = pos2(x(selected + 1), y(value(row.running)));
    if focused.is_some() {
        p.vline(point.x, graph.y_range(), Stroke::new(1., MUTED));
    }
    p.circle_filled(point, 7., PANEL);
    p.circle_filled(point, 4.5, color(value(row.running)));
    let footer = r.left_bottom() + vec2(14., -21.);
    let id = hand_id(&records[row.hit.index]);
    label(
        ui,
        footer,
        format!("{id}    ·    {}", amount(row.delta)),
        14.,
        TEXT,
    );
    right(
        ui,
        pos2(r.right() - 14., footer.y),
        format!("Running  {}", amount(row.running)),
        14.,
        color(value(row.running)),
    );
    response.clicked().then_some(row.hit)
}
