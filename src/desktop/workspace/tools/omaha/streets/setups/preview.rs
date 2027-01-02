use super::super::{draft::STREETS, menus::Sizes};
use super::*;

fn size(field: Sizes) -> String {
    if field.values().is_empty() {
        "Off".into()
    } else {
        field
            .values()
            .iter()
            .map(|p| format!("{p}%"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Both views describe the saved game, never the current editor draft.
pub(super) fn details(ui: &mut Ui, origin: Pos2, entry: &Entry) {
    let g = &entry.recipe;
    let at = |x, y| origin + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let street = chop_solver::cards::parse_board(&g.board)
        .expect("validated setup")
        .len()
        - 3;
    let line = g.opening().map_or("Custom pot", |o| o.title());
    let start = format!("{:?}   ·   {line}", STREETS[street]);
    text(ui, area(0., 0., 660., 28.), &entry.name, 18., MINT);
    board(ui, at(0., 44.), entry, 40.);
    let [first, second] = g.hands.each_ref().map(|s| s.split(',').count());
    let pot = format!(
        "Pot {} chips   ·   Stacks {} / {}",
        g.pot, g.stacks[0], g.stacks[1]
    );
    let hands = format!("Starting hands    {first} first to act   ·   {second} in position");
    heading(ui, at(256., 43.), &pot, 17., TEXT);
    label(ui, at(256., 69.), &hands, 15., TEXT);
    label(ui, at(256., 94.), &start, 14., MUTED);

    ui.painter()
        .rect_filled(area(0., 120., 660., 125.), 10, WELL);
    for (i, title) in ["% of pot", "First to act", "In position", "Raise"]
        .into_iter()
        .enumerate()
    {
        label(ui, at(16. + i as f32 * 168., 139.), title, 14., MUTED);
    }
    let mut report = format!("{start}. {pot}. {hands}. ");
    for (i, s) in STREETS.iter().enumerate() {
        let y = 167. + i as f32 * 28.;
        let color = if i < street { MUTED } else { TEXT };
        label(ui, at(16., y), format!("{s:?}"), 15., color);
        if i < street {
            label(ui, at(184., y), "Before the starting street", 14., color);
            continue;
        }
        let values = g.sizes[i].map(size);
        for (j, v) in values.iter().enumerate() {
            heading(ui, at(184. + j as f32 * 168., y), v, 15., TEXT);
        }
        let [a, b, r] = values;
        report.push_str(&format!(
            "{s:?}. First to act {a}, in position {b}, raise {r}. "
        ));
    }
    let training = Training {
        method: g.method,
        order: g.order,
    }
    .summary();
    let line = format!(
        "{training}   ·   {} rounds   ·   Goal {}%   ·   {} {}",
        g.rounds,
        g.target,
        g.threads,
        if g.threads == 1 { "worker" } else { "workers" }
    );
    let work = if g.extended {
        "500M work cap   ·   15 s soft training limit"
    } else {
        "200M work cap"
    };
    let details = if g.local {
        super::super::spots::Spot::LOCAL_LIMIT
    } else {
        "Raises use the pot after calling."
    };
    let sizes = format!("{work}   ·   {details}");
    label(ui, at(0., 270.), &line, 15., TEXT);
    label(ui, at(0., 294.), &sizes, 14., MUTED);
    readout(ui, area(0., 34., 660., 276.), "settings", || {
        format!(
            "{} {report}Sizes in percent of the pot. {line}. {sizes}",
            entry.tag
        )
    });
}
