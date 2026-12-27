use super::*;
use crate::desktop::model::display_chips;
use wsolver::{
    navigation::{Action, Kind},
    reports::sizes::{Loss, Suggestion},
};

impl Lab {
    pub(super) fn simplify_controls(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let p = r.min;
        let y = p.y + 60.;
        right(
            ui,
            pos2(r.right() - 90., p.y + 13.),
            "Total time (s)",
            14.,
            MUTED,
        );
        let mut changed = fields::input(
            ui,
            rect(r.right() - 80., p.y - 3., 80., 32.),
            TIME,
            &mut self.sizes.seconds,
            false,
        );
        label(ui, p + vec2(244., 46.), "Max loss (bb)", 14., MUTED);
        changed |= fields::input(
            ui,
            rect(p.x + 244., y, r.width() - 494., 34.),
            LOSS,
            &mut self.sizes.loss,
            false,
        );
        label(
            ui,
            pos2(r.right() - 240., p.y + 46.),
            "Try a setup",
            14.,
            MUTED,
        );
        for (x, name, seat) in [
            (240., "Turn example", Seat::Ip),
            (118., "River · 4 sizes", Seat::Oop),
        ] {
            if button(ui, rect(r.right() - x, y, x.min(114.), 34.), name, None) {
                let spot = if seat == Seat::Ip {
                    let mut s: Spot =
                        wsolver::from_json(include_bytes!("../../../../../../examples/turn.json"))
                            .unwrap();
                    s.turn.as_mut().unwrap().bet = vec![33., 66.];
                    s.max_iterations = 500;
                    s.target_exploitability = 0.15;
                    s
                } else {
                    let mut s = Draft::default().spot;
                    let mut ip = s.river.clone();
                    ip.bet.clear();
                    s.river_ip = Some(ip);
                    s.river.bet = vec![50., 100., 150., 300.];
                    s
                };
                self.draft = Draft::new(name, spot).unwrap();
                self.sizes.seat = seat;
                self.sizes.loss = "0.1".into();
                self.sizes.seconds = Options::default().max_seconds.to_string();
                changed = true;
            }
        }
        let seat = self.sizes.seat as usize;
        let actions = &self.draft.openings[seat];
        let opening = actions
            .iter()
            .enumerate()
            .map(|(i, a)| action_with(a, i, display_chips).0)
            .collect::<Vec<_>>()
            .join("   ·   ");
        heading(
            ui,
            p + vec2(0., 116.),
            format!("Current {} (bb)", ["OOP", "IP"][seat]),
            14.,
            BLUE,
        );
        label(ui, p + vec2(130., 116.), opening, 14., TEXT);
        changed
    }
}

pub(super) fn guide(ui: &Ui, r: Rect) {
    let steps = [
        (
            "Which bets could you drop?",
            "Choose your seat and how much expected value you can give up. Press Enter or Run simplification to test every subset of up to four opening bets.",
        ),
        (
            "The other player keeps the same choices",
            "Both players adjust their strategies. Loss is measured from the street start, even for IP after a check. A separate all-in stays available. A bet that becomes a shove can be removed.",
        ),
        (
            "Look for the smallest menu",
            "The high end of the estimated loss must fit your limit and smaller menus must cost too much. The rounding margin is approximate. View a menu to try it without changing Study.",
        ),
    ];
    for (i, (title, body)) in steps.into_iter().enumerate() {
        let y = r.top() + 17. + i as f32 * r.height() / 3.;
        heading(
            ui,
            pos2(r.left(), y),
            title,
            18.,
            if i == 0 { TEXT } else { MINT },
        );
        paragraph(ui, r.with_min_y(y + 21.), body, MUTED);
    }
}

pub(super) fn price(loss: Loss, digits: usize) -> String {
    let low = if loss.lower == 0. {
        "0".into()
    } else {
        number(loss.lower, digits)
    };
    format!("{low} to {}", number(loss.upper, digits))
}

pub(super) fn title(i: usize) -> String {
    if i == 0 {
        "Current".into()
    } else {
        format!("Subset {i}")
    }
}

fn bets(actions: &[Action]) -> String {
    if actions.len() == 1 {
        return "Check only".into();
    }
    actions
        .iter()
        .skip(1)
        .map(|a| {
            let n = display_chips(a.amount);
            if a.kind == Kind::AllIn {
                format!("All-in {n}")
            } else {
                n
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    report: &Simplification<Method>,
    page: &mut usize,
) -> Option<usize> {
    let rows = &report.rows;
    let mut view = None;
    let x = r.left();
    let y = r.top();
    let end = r.right();
    let (headline, reason, color) = match report.suggestion {
        Suggestion::Smaller(i) => {
            let row = &rows[i];
            let keep = match row.choices.len() {
                1 => "Check only".into(),
                n if n > 3 => format!("Keep {} bets", n - 1),
                _ => format!("Keep {} bb", bets(&row.choices)),
            };
            if button(
                ui,
                rect(end - 108., y, 108., 32.),
                "View choice",
                Some(MINT),
            ) {
                view = Some(i);
            }
            let why = if row.choices.len() == 1 {
                "No opening bet is needed within this limit. Always check at this decision."
            } else if row.choices.len() == rows[1].choices.len() {
                "Only check and the separate all-in remain. Both are fixed choices."
            } else {
                "Check stays. Even the low estimate for every smaller menu exceeds your limit."
            };
            (
                format!(
                    "{keep}    ·    Estimated loss {} bb",
                    price(row.loss_bb.unwrap(), 5)
                ),
                why,
                MINT,
            )
        }
        Suggestion::KeepOriginal if rows.len() == 1 => (
            "No removable bets".into(),
            "Check and a separately enabled all-in always stay available.",
            TEXT,
        ),
        Suggestion::KeepOriginal => (
            "Keep the current menu".into(),
            "Every smaller menu exceeds your limit, even at the low end of its estimated loss.",
            BLUE,
        ),
        Suggestion::Inconclusive => (
            "No clear answer".into(),
            "The estimates cannot establish a smallest menu. Try a tighter gap with more rounds.",
            GOLD,
        ),
        Suggestion::Partial => (
            "Incomplete · no recommendation".into(),
            "Every menu must meet the target. View a row to check its stop or failure.",
            GOLD,
        ),
    };
    heading(ui, pos2(x, y + 16.), headline, 18., color);
    label(ui, pos2(x, y + 47.), reason, 14., TEXT);
    let cost = end - 411.;
    let status = end - 221.;
    for (left, label_text) in [
        (x + 8., "Bets (bb) + check"),
        (cost, "Estimated loss (bb)"),
        (status, "Stop · rounds"),
        (end - 128., "Gap (% pot)"),
    ] {
        label(ui, pos2(left, y + 80.), label_text, 13., MUTED);
    }
    let h = ((r.height() - 193.) / 4.).clamp(40., 62.);
    let start = *page * 4;
    for (j, row) in rows.iter().skip(start).take(4).enumerate() {
        let i = start + j;
        let tile = rect(x, y + 94. + h * j as f32, r.width(), h - 2.);
        let y = tile.center().y;
        let picked = report.suggestion == Suggestion::Smaller(i);
        ui.painter().rect_filled(tile, 6, WELL);
        let tint = if picked {
            MINT
        } else if i == 0 {
            BLUE
        } else {
            TEXT
        };
        let menu = bets(&row.choices);
        let summary = if ui
            .painter()
            .layout_no_wrap(menu.clone(), bold(14.), TEXT)
            .size()
            .x
            > cost - x - 16.
        {
            format!("{} bets · View sizes", row.choices.len() - 1)
        } else {
            menu
        };
        heading(ui, pos2(x + 8., y), summary, 14., tint);
        if let Ok(m) = row.result {
            let loss = if i == 0 {
                "Current".into()
            } else {
                row.loss_bb
                    .map_or_else(|| "Unavailable".into(), |v| price(v, 5))
            };
            label(ui, pos2(cost, y), loss, 14., tint);
            let (stop, c) = match m.stopped {
                Stop::Target => ("Met", MINT),
                Stop::Iterations => ("Cap", GOLD),
                Stop::Deadline => ("Time", GOLD),
            };
            label(
                ui,
                pos2(status, y),
                format!("{stop} · {}", m.progress.iterations),
                13.,
                c,
            );
            label(
                ui,
                pos2(end - 128., y),
                number(m.progress.exploitability_pct, 4),
                13.,
                TEXT,
            );
        } else if let Err(issue) = &row.result {
            let why = match issue {
                Issue::Failed(s) if s.contains("max_memory_mb") => "Memory limit exceeded",
                Issue::Failed(_) => "Solve failed · View details",
                _ => table::failure(issue),
            };
            label(
                ui,
                pos2(cost, y),
                format!("Unmeasured   ·   {why}"),
                14.,
                GOLD,
            );
        }
        if button(
            ui,
            rect(end - 55., y - 15., 50., 30.),
            &format!("View {i}"),
            None,
        ) {
            view = Some(i);
        }
    }
    let foot = r.bottom() - 74.;
    label(
        ui,
        pos2(x, foot),
        format!(
            "{}   ·   {} menus   ·   {:.3} s",
            method_name(report.options.schedule),
            rows.len(),
            report.seconds
        ),
        14.,
        TEXT,
    );
    if rows.len() > 4 {
        right(
            ui,
            pos2(end - 170., foot),
            format!("Page {} of {}", *page + 1, rows.len().div_ceil(4)),
            14.,
            TEXT,
        );
        if *page > 0 && button(ui, rect(end - 156., foot - 15., 76., 30.), "Previous", None) {
            *page -= 1;
        }
        if start + 4 < rows.len() && button(ui, rect(end - 74., foot - 15., 74., 30.), "Next", None)
        {
            *page += 1;
        }
    }
    label(
        ui,
        pos2(x, foot + 38.),
        "Both players adapt from the street start, even when IP opens after a check.",
        14.,
        MUTED,
    );
    label(
        ui,
        pos2(x, foot + 61.),
        format!(
            "Loss includes an approximate {} bb rounding margin. View a menu to try it.",
            number(report.margin_bb, 6)
        ),
        14.,
        MUTED,
    );
    view
}
