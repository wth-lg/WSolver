use super::*;

fn ev(row: &Row) -> Option<[f64; 2]> {
    match &row.status {
        Status::Target { root, .. } => Some(root.ev),
        _ => None,
    }
}

fn percent(value: f64) -> String {
    if value > 0. && value < 0.0001 {
        "<0.01%".into()
    } else if value < 1. && value > 0.9999 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * value)
    }
}

pub(super) fn tooltip(ui: &mut Ui, row: &Row) {
    let chance = row.probability * 100.;
    let chance = if chance < 0.000001 {
        format!("{chance:e}")
    } else {
        format!("{chance:.6}")
    };
    ui.strong(format!("{} · {chance}% chance", card_name(row.card)));
    if let Some(s) = &row.showdown {
        let [oop, ip] = s.equity.map(percent);
        ui.label(format!("Equity   OOP {oop}    IP {ip}"));
    }
    if let Some([a, b]) = ev(row) {
        ui.label(format!("Root EV   OOP {a:.3} bb    IP {b:.3} bb"));
    }
    let (name, color) = status(&row.status);
    ui.colored_label(color, name);
}

pub(super) fn show(
    ui: &Ui,
    p: Pos2,
    report: &Report,
    current: &Row,
    pin: Option<&Row>,
    mode: Mode,
) {
    let total = report.rows.len();
    let equity = report.equity.as_ref();
    let mean = equity.map_or_else(
        || "No equity available".to_owned(),
        |a| {
            let [oop, ip] = a.mean.map(percent);
            format!("Mean   OOP {oop}   IP {ip}")
        },
    );
    heading(ui, p + vec2(0., 106.), mean, 14., TEXT);
    let mass = results::coverage(
        equity.map_or(0., |v| v.coverage),
        report.rows.iter().all(|r| r.showdown.is_some()),
    );
    label(
        ui,
        p + vec2(0., 130.),
        format!("{total} legal cards · Equity on {mass}"),
        14.,
        MUTED,
    );
    let fresh = mode != Mode::Equity;
    if fresh {
        let targets = report.rows.iter().filter(|r| ev(r).is_some()).count();
        let share = results::coverage(
            report.strategy.as_ref().map_or(0., |v| v.coverage),
            targets == total,
        );
        let ink = if targets == total { MINT } else { GOLD };
        label(
            ui,
            p + vec2(0., 154.),
            format!("{targets} at target · EV on {share}"),
            14.,
            ink,
        );
    }
    let y = if fresh { 178. } else { 154. };
    label(
        ui,
        p + vec2(0., y),
        "Coverage is by deal chance.",
        14.,
        MUTED,
    );

    let p = p + vec2(244., 0.);
    ui.painter()
        .rect_filled(Rect::from_min_size(p, vec2(672., 192.)), 10, WELL);
    let at = |x, y| p + vec2(x, y);
    for (i, (name, row)) in [("Selected", Some(current)), ("Pinned", pin)]
        .into_iter()
        .enumerate()
    {
        let x = 168. + 170. * i as f32;
        if let Some(row) = row {
            let color = if i == 0 { TEXT } else { BLUE };
            card(ui, rect(p.x + x, p.y + 7., 23., 30.), row.card);
            heading(
                ui,
                at(x + 32., 22.),
                format!("{name} {}", card_name(row.card)),
                16.,
                color,
            );
            let (state, ink) = status(&row.status);
            label(ui, at(x, 49.), results::chance(row), 14., TEXT);
            label(ui, at(x, 173.), state, 14., ink);
        } else {
            heading(ui, at(x, 22.), "Weighted mean", 16., TEXT);
            label(ui, at(x, 49.), "By deal chance", 14., MUTED);
        }
    }
    heading(
        ui,
        at(508., 22.),
        if pin.is_some() { "vs pin" } else { "vs mean" },
        16.,
        TEXT,
    );
    label(ui, at(16., 49.), "Deal chance", 14., MUTED);
    if let Some(row) = pin {
        let diff = signed((current.probability - row.probability) * 100., 3);
        label(ui, at(508., 49.), format!("{diff} pp"), 14., TEXT);
    }
    label(ui, at(16., 173.), "Card status", 14., MUTED);
    if fresh {
        label(ui, at(508., 173.), "EV at target only", 13., MUTED);
    }

    let showdown = |r: &Row| r.showdown.as_ref().map(|s| s.equity);
    let eq_base = pin.map_or_else(|| equity.map(|a| a.mean), showdown);
    let ev_base = pin.map_or_else(|| report.strategy.as_ref().map(|a| a.mean.ev), ev);
    let pair = |is_ev: bool, values: Option<[f64; 2]>, base: Option<[f64; 2]>| {
        let (start, metric) = if is_ev {
            (122., "root EV")
        } else {
            (74., "equity")
        };
        for (seat, (name, color)) in [("OOP", MINT), ("IP", GOLD)].into_iter().enumerate() {
            let y = start + 24. * seat as f32;
            heading(ui, at(16., y), format!("{name} {metric}"), 15., color);
            for (x, v) in [(168., values), (338., base)] {
                let text = match v {
                    None => "—".into(),
                    Some(a) if is_ev => format!("{:.3} bb", a[seat]),
                    Some(a) => percent(a[seat]),
                };
                heading(ui, at(x, y), text, 15., color);
            }
            let text = values.zip(base).map_or_else(
                || "—".into(),
                |(a, b)| {
                    let diff = a[seat] - b[seat];
                    if is_ev {
                        format!("{} bb", signed(diff, 3))
                    } else {
                        format!("{} pp", signed(diff * 100., 2))
                    }
                },
            );
            label(ui, at(508., y), text, 15., TEXT);
        }
    };
    pair(false, showdown(current), eq_base);
    if fresh {
        pair(true, ev(current), ev_base);
    } else {
        label(
            ui,
            at(16., 136.),
            "Quick pass and Solve all add expected values (EV) for cards that meet the target.",
            14.,
            MUTED,
        );
    }
}
