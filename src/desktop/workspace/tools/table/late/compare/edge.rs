//! Compare both directions of a pair while keeping earlier reach fixed.
use super::*;

fn verb(a: Action) -> &'static str {
    match a {
        Action::Fold => "Fold",
        Action::Check => "Check",
        Action::Call => "Call",
        Action::RaiseTo(_) => "Raise",
    }
}

fn cost(ticks: f64) -> String {
    if ticks > 0. && ticks < 0.004 {
        "<0.001".into()
    } else {
        format!("{:.3}", ticks / 4.)
    }
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    spot: &Spot,
    charts: [&Chart; 2],
    i: usize,
    mut pair: [usize; 2],
) -> [usize; 2] {
    let cards = chart::hand(i);
    let x = r.left();
    let y = r.top();
    for (j, &card_id) in cards.iter().enumerate() {
        card(ui, rect(x + j as f32 * 44., y, 39., 54.), card_id);
    }
    let hand = class(i);
    let title = format!("{hand}    ·    {}", spot.actor());
    heading(ui, pos2(x + 98., y + 12.), &title, 20., TEXT);
    label(ui, pos2(x + 98., y + 42.), &spot.line, 14., MUTED);
    if button(
        ui,
        rect(r.right() - 127., y + 4., 127., 36.),
        "Swap moves",
        None,
    ) {
        pair.swap(0, 1);
    }
    let acts = &charts[0].actions;
    if acts.len() == 3 {
        let w = (r.width() - 14.) / 3.;
        for (j, [a, b]) in [[2, 1], [2, 0], [1, 0]].into_iter().enumerate() {
            let text = format!("{} & {}", verb(acts[a]), verb(acts[b]).to_lowercase());
            let bar = rect(x + j as f32 * (w + 7.), y + 69., w, 36.);
            let tab = hit(ui, bar, ("compare pair", a, b));
            if tab.clicked() {
                if !pair.contains(&a) || !pair.contains(&b) {
                    pair = [a, b];
                }
                ui.ctx().request_discard("Change the move comparison");
            }
            let ink = nav_tab(ui, &tab, &text, pair.contains(&a) && pair.contains(&b));
            ui.painter().text(
                bar.center() - vec2(0., 2.),
                Align2::CENTER_CENTER,
                text,
                bold(14.),
                ink,
            );
        }
    }
    let [a, b] = pair;
    let line = format!("{}  minus  {}", spot.moves[a].text, spot.moves[b].text);
    let top = if acts.len() == 3 { y + 131. } else { y + 87. };
    heading(ui, pos2(x, top), &line, 18., TEXT);
    let first = top + 52.;
    let step = ((r.bottom() - first - 104.) / 4.).clamp(33., 54.);
    let labels = [
        "Net difference",
        "Less for missing play",
        "Less 3 standard errors",
        "Adjusted lead",
    ];
    let mut spoken = format!(
        "{title}. Cards {}. {}. {line}. All figures in big blinds. ",
        card_names(&cards),
        spot.line
    );
    label(ui, pos2(x, top + 32.), "Big blinds", 14., MUTED);
    for (j, &name) in labels.iter().enumerate() {
        let row = rect(x, first + step * j as f32, r.width(), step - 4.);
        ui.painter()
            .rect_filled(row, 6, if j == 3 { rgb(24, 53, 65) } else { WELL });
        heading(
            ui,
            row.left_center() + vec2(11., 0.),
            name,
            15.,
            if j == 3 { TEXT } else { MUTED },
        );
    }
    let mut missing = false;
    for (j, c) in charts.iter().enumerate() {
        let tag = if j == 0 { "First run" } else { "Second run" };
        let pos = r.right() - 13. - (1 - j) as f32 * r.width() * 0.26;
        right(
            ui,
            pos2(pos, top + 32.),
            tag,
            15.,
            if j == 0 { MINT } else { BLUE },
        );
        spoken += &format!("{tag}. ");
        let edge = c.practice_edge(i, a, b);
        let values = if let Some(v) = edge {
            [
                chart::signed(v.lead),
                cost(v.continuation_cost),
                cost(3. * v.standard_error),
                chart::signed(v.adjusted),
            ]
        } else {
            missing = true;
            std::array::from_fn(|_| "—".into())
        };
        for (k, value) in values.iter().enumerate() {
            let mid = first + step * (k as f32 + 0.5) - 2.;
            right(ui, pos2(pos, mid), value, 16., TEXT);
            spoken += &format!("{} {}. ", labels[k], value);
        }
    }
    let checks = charts.map(|c| c.practice_check(i));
    let message = match checks {
        _ if missing => "No paired estimate. A dash means there was too little data.".to_owned(),
        [Ok(a), Ok(b)] if a.column == b.column => format!(
            "Practice uses {}. Both runs passed all checks.",
            spot.moves[a.column].text
        ),
        _ => "Study only. One comparison alone cannot qualify a hand.".to_owned(),
    };
    let explain = "Both moves use the same deals. We subtract the possible cost of untrained later moves and three paired standard errors in either direction. Earlier play stays fixed. Figures are rounded.";
    let foot = r.with_min_y(first + step * 4. + 8.);
    paragraph(
        ui,
        foot,
        &message,
        if !missing && qualifies(checks) {
            MINT
        } else {
            GOLD
        },
    );
    paragraph(ui, foot.with_min_y(foot.top() + 25.), explain, MUTED);
    readout(ui, r, "comparison arithmetic", || {
        format!("{spoken}{message} {explain}")
    });
    pair
}
