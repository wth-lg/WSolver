use super::*;
use chop_solver::solve::ComboReport;
use wsolver::{Solution, Stop};

pub(super) fn live(c: &ComboReport) -> bool {
    c.reach > 0. && c.ev.iter().all(|ev| ev.is_some_and(f32::is_finite))
}

fn iterations(n: u32) -> String {
    if n == 1 {
        "1 iteration".into()
    } else {
        format!("{n} iterations")
    }
}

fn status(ui: &Ui, at: Pos2, name: &str, result: &Solution) {
    let (stop, color) = match result.stopped {
        Stop::Target => ("Target met", MINT),
        Stop::Iterations => ("Iteration limit · provisional", GOLD),
        Stop::Deadline => ("Time limit · provisional", GOLD),
    };
    let gap = result.exploitability_pct;
    let gap = if gap != 0. && gap.abs() < 0.00001 {
        format!("{gap:.2e}")
    } else {
        format!("{gap:.5}")
    };
    label(ui, at, format!("{name} gap   {gap}% pot"), 14., TEXT);
    label(
        ui,
        at + vec2(232., 0.),
        format!("{stop}   ·   {}", iterations(result.iterations)),
        14.,
        color,
    );
}

pub(super) struct Selection {
    decision: usize,
    hands: Vec<usize>,
}

impl Selection {
    pub(super) fn new(study: &Study, decision: usize, hand: &Hand) -> Self {
        let nodes = &study.solved.solution().nodes;
        let mut hands: Vec<_> = nodes
            .iter()
            .map(|n| n.combos.iter().position(live).unwrap_or_default())
            .collect();
        let name = cards(hand);
        // Study filters unreachable hands, so its indices are not report indices.
        hands[decision] = nodes[decision]
            .combos
            .iter()
            .position(|c| c.cards == name)
            .expect("Study hands come from this report");
        Self { decision, hands }
    }

    pub(super) fn selected<'a>(&self, study: &'a Study) -> (usize, &'a str) {
        let node = &study.solved.solution().nodes[self.decision];
        (self.decision, &node.combos[self.hands[self.decision]].cards)
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        phase: &Phase,
        count: usize,
    ) {
        let x = r.left();
        let y = r.top();
        let original = study.solved.solution();
        let locked = match phase {
            Phase::Ready(solved) => Some(solved.solution()),
            _ => None,
        };
        heading(ui, pos2(x, y + 17.), "Compare decisions", 20., TEXT);

        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt("comparison")
                .max_rect(rect(x, y + 41., r.width(), 34.))
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().interact_size.y = 34.;
        row.spacing_mut().button_padding = vec2(10., 4.);
        row.spacing_mut().item_spacing.x = 12.;
        ComboBox::from_id_salt("decision")
            .width(338.)
            .height(264.)
            .wrap()
            .show_index(&mut row, &mut self.decision, study.decisions.len(), |i| {
                let path = line(&study.decisions[i]);
                let font = fit(ui, &path, if path.contains('\n') { 13. } else { 15. }, 284.);
                RichText::new(path).size(font.size)
            });
        let node = &study.decisions[self.decision];
        let combos = &original.nodes[self.decision].combos;
        let selected = &mut self.hands[self.decision];
        ComboBox::from_id_salt(("combo", self.decision))
            .width(134.)
            .height(270.)
            .show_index(&mut row, selected, combos.len(), |i| {
                RichText::new(&combos[i].cards).size(15.)
            });

        let current = &combos[*selected];
        for (i, token) in [&current.cards[..2], &current.cards[2..]]
            .into_iter()
            .enumerate()
        {
            if let Ok(c) = chop_solver::cards::parse_card(token) {
                card(ui, rect(x + 502. + 41. * i as f32, y + 30., 36., 50.), c);
            }
        }
        let before = live(current).then_some(current);
        let after = locked.and_then(|result| {
            result.nodes[self.decision]
                .combos
                .iter()
                .find(|c| c.cards == current.cards && live(c))
        });
        label(
            ui,
            pos2(x, y + 95.),
            format!(
                "{} to act   ·   Pot {} bb",
                node.position,
                display_chips(node.pot)
            ),
            14.,
            MUTED,
        );
        let note = match (before, locked, after) {
            (None, Some(_), None) => "Unreachable or no EV in both",
            (None, _, _) => "Unreachable or no EV in original",
            (_, Some(_), None) => "Unreachable or no EV with lock",
            _ => "",
        };
        if !note.is_empty() {
            right(ui, pos2(r.right() - 9., y + 95.), note, 14., GOLD);
        }
        let heading = if count == 0 { "With lock" } else { "With pins" };
        table(ui, pos2(x, y + 126.), node, before, after, heading);

        let spot = study.solved.tree().spot();
        let time = spot
            .max_seconds
            .map(|s| format!("   ·   {s} s budget"))
            .unwrap_or_default();
        label(
            ui,
            pos2(x, y + 357.),
            format!(
                "Target {}% pot   ·   Up to {}{time}",
                chips(spot.target_exploitability),
                iterations(spot.max_iterations)
            ),
            13.,
            MUTED,
        );
        let bottom = pos2(x, y + 384.);
        status(ui, bottom, "Original", original);
        let second = bottom + vec2(0., 26.);
        match phase {
            Phase::Draft => label(
                ui,
                second,
                if count == 0 {
                    "Draft only   ·   Solve now or pin to combine rules."
                } else {
                    "Pending   ·   Solve pinned rules together. The draft is excluded."
                },
                14.,
                GOLD,
            ),
            Phase::Cancelled => label(
                ui,
                second,
                "Cancelled   ·   Edit or solve again.",
                14.,
                MUTED,
            ),
            Phase::Running(_) => label(
                ui,
                second,
                if count == 0 {
                    "Solving the draft…"
                } else {
                    "Solving pinned rules…"
                },
                14.,
                MINT,
            ),
            Phase::Failed(message) => paragraph(
                ui,
                rect(second.x, second.y - 9., r.width(), 38.),
                message,
                CORAL,
            ),
            Phase::Ready(solved) => status(ui, second, "Constrained", solved.solution()),
        }
        paragraph(
            ui,
            rect(x, y + 442., r.width(), 50.),
            "Unlocked hands can adjust. The new gap covers only play allowed by the locks. Frequency changes are in percentage points (pp).",
            MUTED,
        );
    }
}

fn value(ev: f32, change: bool) -> String {
    if ev == 0. {
        "0.000000".into()
    } else if ev.abs() < 0.0000005 {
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
    heading: &str,
) {
    let x = origin.x;
    let y = origin.y;
    let columns = [x + 248., x + 405., x + 570.];
    label(ui, origin, "Action (bb)", 14., MUTED);
    for (i, name) in ["Original", heading, "Change"].iter().enumerate() {
        right(
            ui,
            pos2(columns[i], y),
            name,
            14.,
            if i == 1 { MINT } else { MUTED },
        );
    }
    let height = 204. / node.actions.len() as f32;
    let rails = height > 60.;
    for (i, a) in node.actions.iter().enumerate() {
        let (caption, color) = action(a, i);
        let top = y + 16. + i as f32 * height;
        let mid = top + height * 0.5;
        let offset = if rails { 15. } else { 10. };
        ui.painter().hline(x..=x + 580., top, Stroke::new(1., LINE));
        ui.painter().text(
            pos2(x, mid - offset),
            Align2::LEFT_CENTER,
            &caption,
            fit(ui, &caption, 16., 132.),
            color,
        );
        label(ui, pos2(x, mid + offset), "EV (bb)", 13., MUTED);
        let pair = |column: usize, mix: String, ev: String| {
            let edge = columns[column];
            right(
                ui,
                pos2(edge, mid - offset),
                mix,
                16.,
                if column == 1 { MINT } else { TEXT },
            );
            right(ui, pos2(edge, mid + offset), ev, 14., MUTED);
        };
        for (col, c) in [before, after].into_iter().enumerate() {
            if let Some(c) = c {
                if rails {
                    let rail = rect(columns[col] - 100., mid - 1.5, 100., 3.);
                    ui.painter().rect_filled(rail, 2, LINE);
                    ui.painter().rect_filled(
                        rail.with_max_x(rail.left() + rail.width() * c.strategy[i]),
                        2,
                        color,
                    );
                }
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
