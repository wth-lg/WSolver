use super::*;
use wsolver::reports::{Report, Root, Row, Status};

pub(super) fn chance(row: &Row) -> String {
    if row.probability < 0.00001 {
        "<0.001%".into()
    } else {
        format!("{:.3}%", 100. * row.probability)
    }
}

pub(super) fn coverage(value: f64, complete: bool) -> String {
    if !complete && value >= 0.9995 {
        ">99.9%".into()
    } else {
        reach(value)
    }
}

pub(super) fn average(ui: &Ui, r: Rect, report: &Report, strategy: bool) {
    let equity = report.equity.as_ref();
    block(ui, r, "Weighted average", equity.map(|v| v.mean));
    let complete = report.rows.iter().all(|r| r.showdown.is_some());
    let mass = coverage(equity.map_or(0., |v| v.coverage), complete);
    right(
        ui,
        r.right_top() + vec2(-16., 23.),
        format!("Equity covers {mass}"),
        13.,
        MUTED,
    );
    let body = r.shrink(16.).with_min_y(r.top() + 86.);
    if !strategy {
        paragraph(
            ui,
            body,
            "Showdown equity is each player’s share of the pot if nobody bets again. The average weights cards by their chance after this line.",
            TEXT,
        );
        paragraph(
            ui,
            body.with_min_y(body.top() + 62.),
            "Run fresh solves below to compare play. Only cards that meet the target count toward strategy and EV.",
            MUTED,
        );
        return;
    }
    let mut targets = 0;
    let mut missed = 0;
    let mut cancelled = 0;
    let mut timeout = 0;
    let mut failed = 0;
    for row in &report.rows {
        match row.status {
            Status::Target { .. } => targets += 1,
            Status::Unfinished { .. } => missed += 1,
            Status::Cancelled => cancelled += 1,
            Status::TimeLimit => timeout += 1,
            Status::Failed(_) => failed += 1,
            _ => {}
        }
    }
    let solved = report.strategy.as_ref();
    let all = targets == report.rows.len();
    let share = coverage(solved.map_or(0., |v| v.coverage), all);
    let mut status = format!("{targets} at target · {missed} missed");
    for (n, reason) in [
        (cancelled, "cancelled"),
        (timeout, "timed out"),
        (failed, "failed"),
    ] {
        if n > 0 {
            status.push_str(&format!(" · {n} {reason}"));
        }
    }
    let ink = if all { MINT } else { GOLD };
    label(ui, body.left_top() + vec2(0., 8.), status, 13., ink);
    if let Some(s) = solved {
        root(
            ui,
            body,
            &s.mean,
            &format!("OOP actions · strategy and EV cover {share} of deals"),
        );
    } else {
        paragraph(
            ui,
            body.with_min_y(body.top() + 35.),
            "No card reached the target. Strategy and EV cover 0% of deals. Select a card to see why.",
            MUTED,
        );
    }
}

pub(super) fn detail(ui: &Ui, r: Rect, row: &Row) {
    let title = format!("{}  ·  {} chance", card_name(row.card), chance(row));
    block(ui, r, &title, row.showdown.as_ref().map(|v| v.equity));
    if let Some(s) = &row.showdown {
        let hands = format!("OOP {}  ·  IP {} combos", s.hands[0], s.hands[1]);
        right(ui, r.right_top() + vec2(-16., 23.), hands, 13., MUTED);
    }
    let body = r.shrink(16.).with_min_y(r.top() + 86.);
    let note = match &row.status {
        Status::Target { iterations, gap_pct, root: values } => {
            let summary = format!("At target   ·   {iterations} iterations   ·   gap {gap_pct:.4}%");
            label(ui, body.left_top() + vec2(0., 8.), summary, 13., MINT);
            root(ui, body, values, "OOP actions at this card’s first decision");
            return;
        }
        Status::Unfinished { stopped, iterations, gap_pct } => {
            let why = match stopped {
                Stop::Deadline => "Time limit",
                Stop::Iterations => "Iteration limit",
                Stop::Target => "Gap above target",
            };
            format!("{why} after {iterations} iterations. Gap {gap_pct:.4}% of pot. Target missed, so this card contributes no strategy or EV.")
        }
        Status::Failed(e) => format!("Could not finish this card. {e}"),
        Status::Cancelled => "Stopped before this card. Its deal chance is still included.".into(),
        Status::TimeLimit => "The report ran out of time. This card contributes no strategy or EV.".into(),
        Status::Masked | Status::EquityOnly => {
            "Scroll to see more cards. Best OOP and Best IP put the highest available showdown equities first. Choose a card to return to the deck and solve it.".into()
        }
    };
    paragraph(ui, body, &note, TEXT);
}

fn root(ui: &Ui, r: Rect, values: &Root, caption: &str) {
    let p = r.left_top();
    let (ev_y, caption_y, first_y, step) = if values.actions.len() > 4 {
        (28., 46., 64., 18.)
    } else {
        (33., 55., 77., 20.)
    };
    for i in 0..2 {
        let text = format!("{} EV   {:.3} bb", ["OOP", "IP"][i], values.ev[i]);
        let at = p + vec2(190. * i as f32, ev_y);
        ui.painter().text(
            at,
            Align2::LEFT_CENTER,
            &text,
            fit(ui, &text, 15., 176.),
            TEXT,
        );
    }
    label(ui, p + vec2(0., caption_y), caption, 13., MUTED);
    for (i, (a, prob)) in values.actions.iter().enumerate() {
        let (name, color) = action(a, i);
        let at = p + vec2(190. * (i % 2) as f32, first_y + step * (i / 2) as f32);
        ui.painter().text(
            at,
            Align2::LEFT_CENTER,
            &name,
            fit(ui, &name, 14., 114.),
            color,
        );
        right(ui, at + vec2(176., 0.), reach(*prob), 14., TEXT);
    }
}

fn block(ui: &Ui, r: Rect, title: &str, equity: Option<[f64; 2]>) {
    ui.painter().rect_filled(r, 12, WELL);
    let p = r.min + vec2(16., 23.);
    heading(ui, p, title, 17., TEXT);
    if let Some([oop, ip]) = equity {
        let first = format!("OOP {:.2}%", 100. * oop);
        let second = format!("IP {:.2}%", 100. * ip);
        heading(ui, p + vec2(0., 29.), first, 16., MINT);
        label(ui, p + vec2(147., 29.), "Showdown", 13., MUTED);
        right(ui, pos2(r.right() - 16., p.y + 29.), second, 16., GOLD);
        split(ui, rect(p.x, p.y + 47., r.width() - 32., 7.), oop);
    } else {
        label(
            ui,
            p + vec2(0., 32.),
            "Showdown equity unavailable",
            14.,
            MUTED,
        );
    }
}

pub(super) fn split(ui: &Ui, r: Rect, oop: f64) {
    let mid = r.left() + r.width() * oop as f32;
    ui.painter().rect_filled(r.with_max_x(mid), 2, MINT);
    ui.painter().rect_filled(r.with_min_x(mid), 2, GOLD);
}
