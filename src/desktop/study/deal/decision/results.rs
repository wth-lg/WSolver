use super::explorer::chart;
use super::*;
use wsolver::reports::decisions::{Row, Status, Strategy};

pub(super) fn percent(p: f64) -> String {
    if p > 0. && p < 1e-9 {
        "<0.0000001%".into()
    } else if p > 0. && p < 0.00001 {
        format!("{:.7}%", p * 100.)
    } else if p < 1. && p > 0.99999 {
        ">99.999%".into()
    } else {
        format!("{:.3}%", 100. * p)
    }
}

fn value(strategy: Option<&Strategy>) -> String {
    match strategy.and_then(|s| s.ev) {
        Some(v) if v != 0. && v.abs() < 0.001 => format!("{v:.2e} bb"),
        Some(v) => format!("{v:+.3} bb"),
        None => "—".into(),
    }
}

fn status(row: &Row) -> (&'static str, &str) {
    match &row.status {
        Status::Masked => ("Skip", "Skipped by the card filter."),
        Status::Cancelled => ("Stop", "Cancelled. This card is excluded."),
        Status::TimeLimit => ("Time", "Time limit reached. This card is excluded."),
        Status::Failed(s) if s.contains("max_memory_mb") => ("RAM", s),
        Status::Failed(s) if s.contains("MiB") => ("Limit", s),
        Status::Failed(s) => ("Error", s),
        Status::MissedTarget => (
            "Miss",
            "Provisional solve missed the target. Excluded from averages.",
        ),
        Status::Unreached if row.line_probability == Some(0.) => {
            ("Off", "This line is never played on this card.")
        }
        Status::Unreached => ("Off", "This hand never reaches the decision on this card."),
        Status::Blocked => (
            "Out",
            "Blocked. No compatible pair of hands reaches this card with your selection.",
        ),
        Status::Complete(_) => ("", ""),
    }
}

pub(super) fn show(
    ui: &Ui,
    p: Pos2,
    path: &str,
    data: &Report,
    selected: &mut Option<Card>,
    column: &mut usize,
    open_error: &mut Option<String>,
) -> Option<Action> {
    let actor = SEATS[data.player];
    let who = data
        .hand
        .map_or_else(|| "whole range".into(), |h| h.map(card_name).concat());
    let title = format!("{actor} · {who}    /    {path}");
    ui.painter().text(
        p + vec2(0., 95.),
        Align2::LEFT_CENTER,
        &title,
        fit(ui, &title, 17., 505.),
        TEXT,
    );
    let targets = data
        .rows
        .iter()
        .filter(|r| {
            r.measurement.as_ref().is_some_and(|m| {
                m.stopped == Stop::Target && m.gap_pct <= f64::from(data.target_pct)
            })
        })
        .count();
    let all = targets == data.rows.len();
    let full = all && data.line.is_empty() && data.hand.is_none();
    let cover = |p, complete| {
        if complete {
            "100%".to_string()
        } else {
            percent(p)
        }
    };
    right(
        ui,
        p + vec2(916., 95.),
        format!(
            "{targets}/{} at {}% target   ·   {} of card chance",
            data.rows.len(),
            chips(data.target_pct),
            cover(data.target_mass, all)
        ),
        14.,
        if all { MINT } else { GOLD },
    );
    let mean = data.mean.as_ref();
    label(
        ui,
        p + vec2(0., 123.),
        format!(
            "Covered share of all deals    ·    Mix {}    ·    EV {}",
            cover(data.reached_mass, full),
            cover(data.ev_mass, full && data.ev_mass == data.reached_mass)
        ),
        14.,
        MUTED,
    );
    right(
        ui,
        p + vec2(916., 123.),
        format!("Mean {actor} EV    {}", value(mean)),
        15.,
        TEXT,
    );
    let step = 924. / data.actions.len() as f32;
    for (i, (_, a)) in data.actions.iter().enumerate() {
        let name = name_of(a);
        let pct = mean.map_or_else(|| "—".into(), |s| percent(s.frequencies[i]));
        if button(
            ui,
            rect(p.x + i as f32 * step, p.y + 143., step - 8., 36.),
            &format!("{name}    {pct}"),
            (*column == i).then_some(MINT),
        ) {
            *column = i;
        }
    }
    let name = name_of(&data.actions[*column].1);
    label(
        ui,
        p + vec2(0., 201.),
        format!("{name} frequency   ·   Pick an action above, then a card or use arrows."),
        14.,
        TEXT,
    );
    right(
        ui,
        p + vec2(916., 201.),
        "Street totals in bb · Net EV from street start",
        14.,
        MUTED,
    );
    let prior = *selected;
    let row = grid(ui, p + vec2(0., 219.), data, selected, *column)?;
    if prior != *selected {
        *open_error = None;
    }
    detail(ui, p + vec2(0., 405.), row, data);
    footer(ui, p + vec2(0., 528.), data, row, open_error.as_deref())
}

fn footer(ui: &Ui, p: Pos2, data: &Report, row: &Row, open_error: Option<&str>) -> Option<Action> {
    let note = p + vec2(171., 9.);
    let can_deal = data.parent_stop == Stop::Target;
    if can_deal
        && button(
            ui,
            rect(p.x + 606., p.y, 125., 38.),
            &format!("Choose {}", card_name(row.card)),
            None,
        )
    {
        return Some(Action::Deck(Some(row.card)));
    }
    if let Some(error) = open_error {
        paragraph(ui, rect(note.x, p.y, 420., 38.), error, CORAL);
        return None;
    }
    let basis = if data.hand.is_some() {
        "Card chance × line chance × hand share"
    } else {
        "Card chance × line chance"
    };
    label(
        ui,
        p + vec2(171., 29.),
        format!("Mean at target   ·   {basis}"),
        14.,
        MUTED,
    );
    if !can_deal {
        label(
            ui,
            note,
            "Reach the parent target before dealing in Study.",
            14.,
            GOLD,
        );
    } else if !matches!(row.status, Status::Complete(_)) {
        label(
            ui,
            note,
            "Pick a completed card to open this decision in Study.",
            14.,
            GOLD,
        );
    } else {
        label(
            ui,
            note,
            "Fresh Study solve with both ranges. Results may differ.",
            14.,
            TEXT,
        );
        if button(
            ui,
            rect(p.x + 741., p.y, 175., 38.),
            "Solve at decision",
            Some(MINT),
        ) {
            return Some(Action::SolveAt(row.card));
        }
    }
    None
}

fn grid<'a>(
    ui: &Ui,
    p: Pos2,
    data: &'a Report,
    selected: &mut Option<Card>,
    column: usize,
) -> Option<&'a Row> {
    let mut cells = [None; 52];
    for row in &data.rows {
        let c = usize::from(row.card);
        cells[(3 - c % 4) * 13 + 12 - c / 4] = Some(row);
    }
    let cards = cells.map(|cell| cell.map(|r| r.card));
    if selected.is_none() || !cards.contains(selected) {
        *selected = cards.iter().flatten().next().copied();
    }
    chart::navigate(ui, &cards, selected);
    for (i, cell) in cells.iter().enumerate() {
        let tile = rect(
            p.x + (i % 13) as f32 * 71.,
            p.y + (i / 13) as f32 * 46.,
            64.,
            40.,
        );
        let Some(row) = cell else {
            chart::blocked(ui, tile, i);
            continue;
        };
        let (short, desc) = status(row);
        let (text, fill, color) = if let Status::Complete(s) = &row.status {
            let f = s.frequencies[column];
            (
                reach(f),
                rgb(37, 47, 64).lerp_to_gamma(rgb(26, 111, 98), f as f32),
                TEXT,
            )
        } else {
            (short.to_owned(), WELL, GOLD)
        };
        let pick = chart::tile(ui, tile, row.card, selected, false, fill, (&text, color));
        pick.on_hover_text(format!(
            "{} · {text} · {} chance  {desc}",
            card_name(row.card),
            percent(row.probability)
        ));
    }
    cells
        .into_iter()
        .flatten()
        .find(|r| Some(r.card) == *selected)
}

fn detail(ui: &Ui, p: Pos2, row: &Row, data: &Report) {
    ui.painter()
        .rect_filled(Rect::from_min_size(p, vec2(916., 106.)), 10, WELL);
    card(
        ui,
        Rect::from_min_size(p + vec2(12., 12.), vec2(36., 48.)),
        row.card,
    );
    let at = |x, y| p + vec2(x, y);
    let opt = |p: Option<f64>| p.map_or_else(|| "—".into(), percent);
    let hand = if data.hand.is_some() {
        format!("    ·    Hand on line {}", opt(row.hand_probability))
    } else {
        String::new()
    };
    let stats = format!(
        "{}    ·    Card {}    ·    Line on card {}{hand}",
        card_name(row.card),
        percent(row.probability),
        opt(row.line_probability)
    );
    ui.painter().text(
        at(62., 22.),
        Align2::LEFT_CENTER,
        &stats,
        fit(ui, &stats, 15., 580.),
        TEXT,
    );
    if let Some(m) = &row.measurement {
        right(
            ui,
            at(900., 22.),
            format!(
                "{} iterations    ·    Gap {}",
                m.iterations,
                percent(m.gap_pct / 100.)
            ),
            14.,
            MUTED,
        );
    }
    if let Status::Complete(s) = &row.status {
        let mix = data
            .actions
            .iter()
            .enumerate()
            .map(|(i, (_, a))| format!("{}  {}", name_of(a), percent(s.frequencies[i])))
            .collect::<Vec<_>>()
            .join("     ");
        ui.painter().text(
            at(62., 53.),
            Align2::LEFT_CENTER,
            &mix,
            fit(ui, &mix, 15., 830.),
            MINT,
        );
        let scope = if s.ev_share == 0. {
            "No usable hand values".into()
        } else {
            format!("EV covers {} of the selection here", percent(s.ev_share))
        };
        label(
            ui,
            at(14., 83.),
            format!(
                "{} EV    {}      ·      {scope}      ·      Joint chance {}",
                SEATS[data.player],
                value(Some(s)),
                opt(row.joint_mass())
            ),
            14.,
            TEXT,
        );
    } else {
        let reason = if matches!(row.status, Status::Blocked)
            && data.hand.is_some_and(|h| h.contains(&row.card))
        {
            "Blocked. The next card is already in your hand."
        } else {
            status(row).1
        };
        paragraph(ui, rect(p.x + 62., p.y + 45., 832., 56.), reason, GOLD);
    }
}
