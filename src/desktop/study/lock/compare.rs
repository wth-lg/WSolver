use super::*;
use chop_solver::solve::ComboReport;
use wsolver::{Solution, Stop};

fn live(c: &&ComboReport) -> bool {
    c.reach > 0. && c.ev.iter().all(|ev| ev.is_some_and(f32::is_finite))
}

fn status(ui: &Ui, at: Pos2, name: &str, result: &Solution) {
    let (stop, color) = match result.stopped {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Iteration limit · provisional", GOLD),
        Stop::Deadline => ("Time limit · provisional", GOLD),
    };
    label(
        ui,
        at,
        format!("{name} gap   {:.5}% pot", result.exploitability_pct),
        14.,
        TEXT,
    );
    label(
        ui,
        at + vec2(232., 0.),
        format!("{stop}   ·   {} iterations", result.iterations),
        14.,
        color,
    );
}

pub(super) fn show(ui: &Ui, r: Rect, study: &Study, index: usize, hand: &Hand, phase: &Phase) {
    let x = r.left();
    let y = r.top();
    let original = study.solved.solution();
    let locked = match phase {
        Phase::Ready(solved) => Some(solved.solution()),
        _ => None,
    };
    let node = &study.decisions[index];
    let name = cards(hand);
    let before = original.nodes[index]
        .combos
        .iter()
        .find(|c| c.cards == name)
        .filter(live);
    let after = locked
        .and_then(|result| result.nodes[index].combos.iter().find(|c| c.cards == name))
        .filter(live);
    heading(ui, pos2(x, y + 20.), "Compare strategies", 20., TEXT);
    label(
        ui,
        pos2(x, y + 60.),
        format!("{}   ·   {name}", line(node)),
        16.,
        TEXT,
    );
    if before.is_none() {
        label(
            ui,
            pos2(x, y + 95.),
            "Unreachable in the original",
            14.,
            GOLD,
        );
    } else if locked.is_some() && after.is_none() {
        label(
            ui,
            pos2(x, y + 95.),
            "Unreachable with this lock",
            14.,
            GOLD,
        );
    } else {
        label(
            ui,
            pos2(x, y + 95.),
            format!("{} to act   ·   Pot {} bb", node.position, chips(node.pot)),
            14.,
            MUTED,
        );
    }
    table(ui, pos2(x, y + 126.), node, before, after);

    let bottom = pos2(x, y + 378.);
    status(ui, bottom, "Original", original);
    let second = bottom + vec2(0., 26.);
    match phase {
        Phase::Draft => label(
            ui,
            second,
            "Changes pending   ·   Solve to compare this rule.",
            14.,
            GOLD,
        ),
        Phase::Running => label(ui, second, "Solving with your rule…", 14., MINT),
        Phase::Failed(message) => paragraph(
            ui,
            rect(second.x, second.y - 9., r.width(), 38.),
            message,
            CORAL,
        ),
        Phase::Ready(solved) => status(ui, second, "Locked", solved.solution()),
    }
    paragraph(
        ui,
        rect(x, y + 442., r.width(), 50.),
        "The rule is an assumption. The other player can adjust. The locked gap measures only the strategies allowed by this rule.",
        MUTED,
    );
}

fn value(ev: f32, change: bool) -> String {
    if ev != 0. && ev.abs() < 0.0000005 {
        "≈ 0".into()
    } else if change {
        format!("{ev:+.6}")
    } else {
        format!("{ev:.6}")
    }
}

fn table(
    ui: &Ui,
    origin: Pos2,
    node: &Decision,
    before: Option<&ComboReport>,
    after: Option<&ComboReport>,
) {
    let x = origin.x;
    let y = origin.y;
    let columns = [x + 248., x + 405., x + 570.];
    label(ui, origin, "Action (bb)", 14., MUTED);
    for (i, name) in ["Original", "With lock", "Change"].iter().enumerate() {
        right(
            ui,
            pos2(columns[i], y),
            name,
            14.,
            if i == 1 { MINT } else { MUTED },
        );
    }
    for (i, a) in node.actions.iter().enumerate() {
        let (caption, color) = action(a, i);
        let mid = y + 38. + i as f32 * 55.;
        ui.painter()
            .hline(x..=x + 580., mid - 22., Stroke::new(1., LINE));
        ui.painter().text(
            pos2(x, mid - 4.),
            Align2::LEFT_CENTER,
            &caption,
            fit(ui, &caption, 16., 132.),
            color,
        );
        label(ui, pos2(x, mid + 16.), "EV (bb)", 13., MUTED);
        let pair = |column: usize, mix: String, ev: String| {
            let edge = columns[column];
            right(
                ui,
                pos2(edge, mid - 4.),
                mix,
                16.,
                if column == 1 { MINT } else { TEXT },
            );
            right(ui, pos2(edge, mid + 16.), ev, 14., MUTED);
        };
        for (col, c) in [before, after].into_iter().enumerate() {
            if let Some(c) = c {
                let frequency = c.strategy[i] * 100.;
                let mix = if frequency > 0. && frequency < 0.005 {
                    "<0.01%".into()
                } else if frequency > 99.995 && frequency < 100. {
                    ">99.99%".into()
                } else {
                    format!("{frequency:.2}%")
                };
                pair(col, mix, value(c.ev[i].unwrap(), false));
            } else {
                pair(col, "—".into(), "—".into());
            }
        }
        if let (Some(a), Some(b)) = (before, after) {
            pair(
                2,
                format!("{:+.2} pp", (b.strategy[i] - a.strategy[i]) * 100.),
                value(b.ev[i].unwrap() - a.ev[i].unwrap(), true),
            );
        } else {
            pair(2, "—".into(), "—".into());
        }
    }
}
