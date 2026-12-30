use super::*;

fn amount(ticks: f64) -> String {
    if ticks != 0. && ticks.abs() < 0.01 {
        "≈ 0".into()
    } else {
        deal::bb(ticks / 100.)
    }
}

pub(super) fn show(ui: &Ui, r: Rect, c: &Comparison, study: &Study) {
    let (x, y, w) = (r.left(), r.top(), r.width());
    let trials = c.trials();
    let title = match trials.iter().filter(|v| v.stop == Stop::Target).count() {
        2 => "Both met the goal".to_string(),
        1 => format!(
            "{} met the goal",
            trials.iter().find(|v| v.stop == Stop::Target).unwrap().name
        ),
        _ if study.target_pct == 0. => "No goal set".to_string(),
        _ => "Both short of the goal".to_string(),
    };
    let ok = trials.iter().all(|v| v.stop == Stop::Target);
    heading(
        ui,
        pos2(x, y + 19.),
        &title,
        22.,
        if ok { MINT } else { GOLD },
    );
    let actor = trials[0].analysis.decision.seat;
    let goal = goal(study.target_pct);
    let limit = format!("{goal}   ·   Up to {} rounds each", study.rounds);
    deal::fit(ui, rect(x, y + 48., w, 28.), &limit, 15., MUTED);
    readout(ui, rect(x, y, w - 140., 76.), "comparison goal", || {
        format!("{title}. {limit}")
    });
    let edge = |i| {
        if i == 0 {
            x + w * 0.655
        } else {
            r.right() - 12.
        }
    };
    for (i, t) in trials.iter().enumerate() {
        right(ui, pos2(edge(i), y + 102.), t.name, 18., [MINT, BLUE][i]);
    }
    let h = ((r.height() - 256.) / 7.).min(55.);
    let rows = [
        (
            "Stop reason".into(),
            trials.each_ref().map(|v| {
                match v.stop {
                    Stop::Target => "Goal",
                    Stop::Time => "Time",
                    Stop::Rounds => "Rounds",
                }
                .to_owned()
            }),
        ),
        (
            "Round kept / last".into(),
            trials
                .each_ref()
                .map(|v| format!("{} / {}", v.kept.round, v.last.round)),
        ),
        (
            "Largest gain".into(),
            trials.each_ref().map(|v| deal::gap(v.kept.worst_pct)),
        ),
        (
            "Line on this board".into(),
            trials.each_ref().map(|v| {
                v.analysis
                    .decision
                    .reach
                    .map_or_else(|| "No deal".into(), frequency)
            }),
        ),
        (
            format!("Seat {} here (bb)", actor + 1),
            trials.each_ref().map(|v| {
                let a = &v.analysis;
                a.decision.rates.as_ref().map_or_else(
                    || "Unplayed".into(),
                    |_| {
                        let ticks = a
                            .decision
                            .hands
                            .iter()
                            .zip(&a.prices)
                            .filter_map(|(h, q)| Some(h.share? * q.as_ref()?.policy))
                            .sum::<f64>();
                        amount(ticks)
                    },
                )
            }),
        ),
        (
            format!("Seat {} overall (bb)", actor + 1),
            trials
                .each_ref()
                .map(|v| amount(v.kept.values[actor].policy)),
        ),
        (
            "Training time".into(),
            trials
                .each_ref()
                .map(|v| format!("{:.1} ms", v.last.elapsed.as_secs_f64() * 1000.)),
        ),
    ];
    for (j, (name, pair)) in rows.iter().enumerate() {
        let band = rect(x, y + 123. + j as f32 * h, w, h - 3.);
        if j % 2 == 0 {
            ui.painter().rect_filled(band, 6, WELL);
        }
        let row = band.center().y;
        label(ui, pos2(x + 11., row), name, 15., MUTED);
        for (i, value) in pair.iter().enumerate() {
            right(ui, pos2(edge(i), row), value, 15., TEXT);
        }
        readout(ui, band, ("method score", j), || {
            format!(
                "{name}. {} {}. {} {}.",
                trials[0].name, pair[0], trials[1].name, pair[1]
            )
        });
    }
    let note = if study.target_pct == 0. {
        "There was no accuracy goal. The largest gain measures how much one player could improve alone against the other two."
    } else if ok {
        "The largest gain measures how much one player could improve alone. Both passed this check. Their strategies can still differ."
    } else {
        "At least one run lacks a passing accuracy check. Treat the returns as estimates. Try more rounds or a longer time limit in Solver."
    };
    let area = rect(x, y + 136. + 7. * h, w, 65.);
    paragraph(ui, area, note, if ok { MUTED } else { GOLD });
    readout(ui, area, "read method scores", || note.into());
}
