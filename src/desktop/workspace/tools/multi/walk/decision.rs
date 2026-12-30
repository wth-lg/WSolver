use super::*;

pub(super) fn name(action: Action, n: Node<'_>, child: Node<'_>) -> String {
    match action {
        Action::Check => "Check".into(),
        Action::Fold => "Fold".into(),
        Action::Call => {
            let a = n.actor().unwrap();
            format!("Call {} bb", bb(child.committed()[a] - n.committed()[a]))
        }
        Action::RaiseTo(v) => {
            let verb = if n.bets().iter().all(|&c| c == 0) {
                "Bet"
            } else {
                "Raise to"
            };
            format!("{verb} {} bb", bb(v))
        }
    }
}

pub(super) fn can_lock(a: &Analysis, node: Node<'_>) -> bool {
    node.choices().len() > 1 && a.decision.hands.iter().any(|h| h.lock.is_none())
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    p: &Step,
    node: Node<'_>,
    a: &Analysis,
    sizes: bool,
) -> Option<Step> {
    let d = &a.decision;
    let x = r.left();
    let y = r.top();
    let seat = d.seat + 1;
    let title = format!("Seat {seat} to act");
    heading(ui, pos2(x, y + 17.), &title, 24., TEXT);
    let note = match d.reach {
        None => "No deals fit these cards. Go back to change the board.".into(),
        Some(0.) => "The strategy never takes this line. You can still explore a move.".into(),
        Some(v) => format!(
            "This line is played {} of the time on this board.",
            frequency(v)
        ),
    };
    label(ui, pos2(x, y + 54.), &note, 15., MUTED);
    readout(ui, r.with_max_y(y + 68.), "action", || {
        format!("{title}. {note}")
    });
    let cols = |f: f32, y| pos2(x + f * r.width(), y);
    label(ui, cols(0.025, y + 96.), "Choose a move", 14., MUTED);
    right(ui, cols(0.71, y + 96.), "How often", 14., MUTED);
    right(ui, cols(0.97, y + 96.), "Net (bb)", 14., MUTED);
    let count = node.choices().len();
    let h = ((r.height() - 191.) / count as f32).min(73.);
    for (i, (action, child)) in node.choices().enumerate() {
        let row = rect(x, y + 114. + i as f32 * h, r.width(), h - 6.);
        let label = name(action, node, child);
        let value = d.rates.as_ref().map(|_| {
            d.hands
                .iter()
                .zip(&a.prices)
                .filter_map(|(hand, v)| Some(hand.share? * v.as_ref()?.after[i]))
                .sum::<f64>()
                / 100.
        });
        let gain = value.map_or_else(|| "—".into(), net_bb);
        let freq = d
            .rates
            .as_ref()
            .map_or_else(|| "—".into(), |v| frequency(v[i]));
        let detail = if let (Some(rates), Some(v)) = (&d.rates, value) {
            format!(
                "{} of the range. Net {} bb.",
                crate::desktop::deal::frequency(rates[i]),
                if v.abs() < 0.0005 && v != 0. {
                    crate::desktop::deal::bb(v)
                } else {
                    gain.clone()
                }
            )
        } else {
            "No deals take this line.".into()
        };
        let color = match action {
            Action::Check | Action::Call => MINT,
            Action::Fold => BLUE,
            Action::RaiseTo(_) => GOLD,
        };
        let pick = hit(ui, row, ("action", node.index(), i));
        pick.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        ui.ctx()
            .accesskit_node_builder(pick.id, |n| n.set_description(detail.clone()));
        ui.painter().rect_filled(
            row,
            8,
            if pick.hovered() {
                rgb(35, 46, 61)
            } else {
                WELL
            },
        );
        if pick.has_focus() {
            outline(ui, row, 8, TEXT);
        }
        let mid = row.center().y;
        heading(ui, cols(0.025, mid), &label, 15., color);
        right(ui, cols(0.71, mid), &freq, 15., TEXT);
        right(ui, cols(0.97, mid), &gain, 15., TEXT);
        if let Some(rates) = &d.rates {
            let f = rates[i] as f32;
            let bar = rect(row.left() + 8., row.bottom() - 5., row.width() - 16., 3.);
            ui.painter().rect_filled(bar, 2, LINE);
            if f > 0. {
                ui.painter()
                    .rect_filled(bar.with_max_x(bar.left() + bar.width() * f), 2, color);
            }
        }
        if pick.on_hover_text(detail).clicked() {
            return Some(Step {
                id: child.index(),
                board: p.board.clone(),
                label: format!("Seat {seat}  ·  {label}"),
            });
        }
    }
    let n = d.hands.iter().filter(|h| h.lock.is_some()).count();
    let hint = if sizes {
        "Net is the result in bb if every hand takes this move, then plays as solved.".into()
    } else if n == 0 {
        "Net shows what this seat would earn from the start if every hand took that move and then followed the strategy.".into()
    } else {
        let status = if n == 1 { "has" } else { "have" };
        format!(
            "{n} of {} hands {status} a lock here. Net tries the same move for all hands, then follows the strategy. Practice skips locked hands.",
            d.hands.len()
        )
    };
    let mut band = r.with_min_y(r.bottom() - 58.);
    if sizes {
        band.max.x -= 289.;
    } else if can_lock(a, node) {
        band.max.x -= 145.;
    }
    paragraph(ui, band, &hint, MUTED);
    readout(ui, band, "prices", || hint.clone());
    None
}
