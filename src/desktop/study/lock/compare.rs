mod hands;
use super::*;
use crate::desktop::model::schedule_name;
use chop_solver::solve::ComboReport;
use wsolver::postflop::sharing::Mode;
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

pub(super) fn status_text(name: &str, result: &Solution) -> (String, String, Color32) {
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
    (
        format!("{name} gap   {gap}% pot"),
        format!("{stop}   ·   {}", iterations(result.iterations)),
        color,
    )
}

fn status(ui: &Ui, at: Pos2, name: &str, result: &Solution) {
    let (gap, stop, color) = status_text(name, result);
    label(ui, at, &gap, 14., TEXT);
    label(ui, at + vec2(258., 0.), &stop, 14., color);
    readout(
        ui,
        rect(at.x, at.y - 11., 578., 22.),
        ("solve status", name),
        || format!("{gap}. {stop}"),
    );
}

fn storage(original: &Solved, locked: Option<&Solved>) -> String {
    let Method::Compact(info) = original.method() else {
        return "Native   ·   Unlocked hands can adjust to your rules.".into();
    };
    let name = schedule_name(info.schedule);
    let Some(result) = locked else {
        return format!("Compact · {name}   ·   Only suits with the same rules can share storage.");
    };
    let use_of = |s: &Solved| {
        let kind = match s.method() {
            Method::Compact(data) if data.storage == Mode::Suits => "shared",
            _ => "separate",
        };
        format!("{:.2} {kind}", s.estimate().total_mb)
    };
    format!(
        "Compact · {name}   ·   Est. MiB   ·   Original {}   ·   With rules {}",
        use_of(original),
        use_of(result)
    )
}

// Rule::lock writes an exact comma-separated list of physical hands.
fn forced_cost(solved: &Solved, node: usize, hand: &ComboReport) -> Option<String> {
    let line = &solved.tree().decisions()[node].line;
    let forced = solved.tree().spot().locks.iter().any(|lock| {
        &lock.line == line
            && lock
                .hands
                .as_ref()
                .is_some_and(|s| s.split(',').any(|h| h == hand.cards))
    });
    if !forced {
        return None;
    }
    let best = hand.ev.iter().flatten().copied().reduce(f32::max)?;
    let loss: f64 = hand
        .ev
        .iter()
        .zip(&hand.strategy)
        .map(|(ev, &p)| (f64::from(best) - f64::from(ev.unwrap())) * f64::from(p))
        .sum();
    let cost = if loss > 0. && loss < 0.001 {
        "<0.001".into()
    } else {
        format!("{loss:.3}")
    };
    Some(format!("Forced mix cost vs best action   {cost} bb"))
}

// A missing EV alone cannot distinguish a blocked hand from an unreachable line.
fn missing(solved: &Solved, index: usize, row: usize) -> &'static str {
    match solved.distribution(index) {
        Ok(None) => "With rules · No deals reach this line",
        Ok(Some(deals)) => {
            let hand = &deals.hands[deals.decision.player][row];
            if hand.reach == 0. {
                "With rules · This hand never reaches this line"
            } else if hand.probability == 0. {
                "With rules · No compatible opponent here"
            } else {
                "With rules · Action values unavailable"
            }
        }
        Err(_) => "With rules · Reach unavailable",
    }
}

pub(super) struct Selection {
    decision: usize,
    hands: Vec<usize>,
    picker: hands::Picker,
    unavailable: Option<&'static str>,
}

impl Selection {
    pub(super) fn at_opening(&mut self) {
        self.decision = 0;
        self.unavailable = None;
        self.picker = hands::Picker::default();
    }

    pub(super) fn new(study: &Study, decision: usize, hand: &Hand) -> Self {
        Self::named(study, decision, &cards(hand))
    }

    pub(super) fn named(study: &Study, decision: usize, name: &str) -> Self {
        let nodes = &study.solved.solution().nodes;
        let mut hands: Vec<_> = nodes
            .iter()
            .map(|n| n.combos.iter().position(live).unwrap_or_default())
            .collect();
        // Study filters unreachable hands, so its indices are not report indices.
        hands[decision] = nodes[decision]
            .combos
            .iter()
            .position(|c| c.cards == name)
            .expect("Study and change rows come from this report");
        Self {
            decision,
            hands,
            picker: hands::Picker::default(),
            unavailable: None,
        }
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
        (source, rate): (Tab, &rate::Input),
        scale: f32,
    ) {
        let x = r.left();
        let y = r.top();
        let original = study.solved.solution();
        let locked = match phase {
            Phase::Ready(result) => Some(result.solved.as_ref()),
            _ => None,
        };
        heading(
            ui,
            pos2(x, y + 17.),
            "Compare decisions",
            (20. * scale).min(22.),
            TEXT,
        );

        let cursor = (self.decision, self.hands[self.decision]);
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
                let font = fit(
                    ui,
                    &path,
                    if path.contains('\n') {
                        13.
                    } else {
                        15. * scale
                    },
                    284.,
                );
                RichText::new(path).size(font.size)
            });
        let node = &study.decisions[self.decision];
        let combos = &original.nodes[self.decision].combos;
        let selected = &mut self.hands[self.decision];
        self.picker
            .show(&mut row, self.decision, selected, combos, scale);

        // A new solve always passes through Running. Check support only once per selection.
        if locked.is_none() || cursor != (self.decision, *selected) {
            self.unavailable = None;
        }
        let current = &combos[*selected];
        for (i, token) in [&current.cards[..2], &current.cards[2..]]
            .into_iter()
            .enumerate()
        {
            if let Ok(c) = chop_solver::cards::parse_card(token) {
                card(ui, rect(x + 502. + 41. * i as f32, y + 40., 36., 50.), c);
            }
        }
        let before = live(current).then_some(current);
        let changed = locked.and_then(|s| {
            s.solution().nodes[self.decision]
                .combos
                .iter()
                .enumerate()
                .find(|(_, c)| c.cards == current.cards)
        });
        let after = changed.map(|(_, hand)| hand).filter(|c| live(c));
        let seat = format!(
            "{} to act   ·   Pot {} bb",
            node.position,
            display_chips(node.pot)
        );
        label(ui, pos2(x, y + 100.), &seat, 14., MUTED);
        readout(ui, rect(x, y + 90., 200., 20.), "comparison seat", || {
            seat.clone()
        });
        let notice = match (locked, changed, after) {
            (Some(s), Some((row, _)), None) => *self
                .unavailable
                .get_or_insert_with(|| missing(s, self.decision, row)),
            (Some(_), None, _) => "With rules · Hand unavailable",
            _ if node.line_probability == 0. => "Original · No deals reach this line",
            _ if before.is_none() => "Original · Hand unreachable or EV unavailable",
            _ => "",
        };
        let edge = pos2(r.right() - 9., y + 100.);
        if !notice.is_empty() {
            right(ui, edge, notice, 14., GOLD);
            readout(
                ui,
                rect(x + 200., y + 90., r.width() - 200., 20.),
                "availability",
                || notice.into(),
            );
        } else if let (Some(result), Some(hand)) = (locked, after)
            && let Some(cost) = forced_cost(result, self.decision, hand)
        {
            right(ui, edge, &cost, 14. * scale, TEXT);
            readout(
                ui,
                rect(x + 200., y + 90., r.width() - 200., 20.),
                "forced cost",
                || cost.clone(),
            );
        }
        let heading = match source {
            Tab::Draft => "With lock",
            Tab::Pins => "With pins",
            Tab::Rate => "With rate",
        };
        if locked.is_none()
            && source == Tab::Draft
            && study.board.len() == 5
            && study.solved.tree().spot().locks.is_empty()
        {
            original_hand(ui, r, node, before, scale);
        } else {
            table(ui, pos2(x, y + 126.), node, before, after, heading);
        }

        let detail = if source == Tab::Rate {
            rate.storage(&study.solved, locked)
        } else {
            storage(&study.solved, locked)
        };
        ui.painter().text(
            pos2(x, y + 355.),
            Align2::LEFT_CENTER,
            &detail,
            fit(ui, &detail, 14., r.width()),
            TEXT,
        );
        readout(
            ui,
            rect(x, y + 344., r.width(), 22.),
            "comparison storage",
            || detail.clone(),
        );
        let spot = study.solved.tree().spot();
        let time = spot
            .max_seconds
            .map(|s| format!("   ·   {s} s budget"))
            .unwrap_or_default();
        let settings = match locked.map(|s| s.tree().spot().max_memory_mb) {
            Some(mib) if mib != spot.max_memory_mb => format!(
                "Target {}%   ·   {} max{time}   ·   Study {} MiB   ·   This run {mib} MiB",
                chips(spot.target_exploitability),
                iterations(spot.max_iterations),
                spot.max_memory_mb
            ),
            _ => format!(
                "Target {}% pot   ·   Up to {}{time}   ·   {} MiB limit",
                chips(spot.target_exploitability),
                iterations(spot.max_iterations),
                spot.max_memory_mb
            ),
        };
        ui.painter().text(
            pos2(x, y + 377.),
            Align2::LEFT_CENTER,
            &settings,
            fit(ui, &settings, 13., r.width()),
            MUTED,
        );
        readout(
            ui,
            rect(x, y + 366., r.width(), 22.),
            "solver settings",
            || settings.clone(),
        );
        let bottom = pos2(x, y + 404.);
        status(ui, bottom, "Original", original);
        let second = bottom + vec2(0., 27.);
        let message = |text: &str, col| {
            label(ui, second, text, 14., col);
            readout(
                ui,
                rect(second.x, second.y - 11., r.width(), 22.),
                "experiment progress",
                || text.into(),
            );
        };
        match phase {
            Phase::Preview(_) | Phase::Estimate(_) => return,
            Phase::Measuring(_) => message("Checking memory for the new solve…", MINT),
            Phase::Previewing(_) => {
                message("Pricing the draft against the original strategies…", MINT)
            }
            Phase::Draft => message(
                if source == Tab::Rate {
                    "Choose an opening action and its overall frequency."
                } else if source == Tab::Draft {
                    "Solve with lock trains both seats again while keeping your rule fixed."
                } else {
                    "Pending   ·   Solve pinned rules together. The draft is excluded."
                },
                GOLD,
            ),
            Phase::Cancelled => message("Cancelled   ·   Edit or solve again.", MUTED),
            Phase::Running(_) => message(
                if source == Tab::Rate {
                    "Training both seats with the opening target…"
                } else if source == Tab::Draft {
                    "Solving the draft…"
                } else {
                    "Solving pinned rules…"
                },
                MINT,
            ),
            Phase::Failed(message) => note(
                ui,
                rect(second.x, second.y - 9., r.width(), r.bottom() - second.y),
                message,
                15. * scale,
                CORAL,
            ),
            Phase::Ready(result) => status(ui, second, "Constrained", result.solved.solution()),
        }
        if !matches!(phase, Phase::Failed(_)) {
            let help = if after.is_none() && changed.is_some() {
                "Both hands must reach this line without sharing a card. A dash means there is no value to compare. Try an earlier decision."
            } else if source == Tab::Rate {
                if locked.is_some() {
                    "The gap allows only changes that keep the overall rate. EV shows each choice in bb. Change shows percentage points (pp)."
                } else {
                    "The table follows one hand. Across the whole range, some hands may bet more and others less."
                }
            } else if locked.is_some() {
                "The gap counts only changes your rules allow. EV estimates each choice here, even a forbidden one. pp = percentage points."
            } else {
                "Use as draft selects this decision and hand for editing."
            };
            let area = if locked.is_some() && (study.board.len() == 5 || source == Tab::Rate) {
                rect(x, y + 449., r.width(), 48.)
            } else {
                rect(x, y + 455., r.width(), 75.)
            };
            note(ui, area, help, 14. * scale, MUTED);
        }
    }
}

// Until a solve exists, show just the inspected hand. It can differ from the draft.
fn original_hand(ui: &Ui, r: Rect, node: &Decision, hand: Option<&ComboReport>, scale: f32) {
    let x = r.left();
    let y = r.top() + 132.;
    let edge = r.right() - 10.;
    label(ui, pos2(x, y), "Action (bb)", 14. * scale, MUTED);
    right(ui, pos2(edge - 170., y), "Original mix", 14. * scale, MUTED);
    right(ui, pos2(edge, y), "EV (bb)", 14. * scale, MUTED);
    let step = (175. / node.actions.len() as f32).min(44.);
    for (i, a) in node.actions.iter().enumerate() {
        let (name, color) = action(a, i);
        let top = y + 16. + step * i as f32;
        ui.painter().hline(r.x_range(), top, Stroke::new(1., LINE));
        let mid = top + step * 0.5;
        heading(ui, pos2(x, mid), name, 16. * scale, color);
        if let Some(c) = hand {
            right(
                ui,
                pos2(edge - 170., mid),
                preview::pct(c.strategy[i].into()),
                16. * scale,
                TEXT,
            );
            right(
                ui,
                pos2(edge, mid),
                value(c.ev[i].unwrap(), false),
                16. * scale,
                TEXT,
            );
        }
    }
    if node.actions.len() <= 3 {
        note(
            ui,
            rect(x, y + 154., r.width(), 58.),
            "Preview mix shows how the other player could respond. Your other hands keep their original play.",
            15. * scale,
            TEXT,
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
        let mut cells = [None, None, None];
        let mut pair = |column: usize, mix: String, ev: String| {
            let edge = columns[column];
            right(
                ui,
                pos2(edge, mid - offset),
                &mix,
                16.,
                if column == 1 { MINT } else { TEXT },
            );
            right(ui, pos2(edge, mid + offset), &ev, 14., MUTED);
            if mix != "—" {
                cells[column] = Some((mix, ev));
            }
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
            let delta = (b.strategy[i] - a.strategy[i]) * 100.;
            let change = if delta != 0. && delta.abs() < 0.005 {
                if delta < 0. {
                    "down <0.01 pp"
                } else {
                    "up <0.01 pp"
                }
                .into()
            } else {
                format!("{delta:+.2} pp")
            };
            pair(2, change, value(b.ev[i].unwrap() - a.ev[i].unwrap(), true));
        } else {
            pair(2, "—".into(), "—".into());
        }
        readout(
            ui,
            rect(x, top, 580., height),
            ("compare action", i),
            || {
                let cell = |n: usize| {
                    cells[n].as_ref().map_or_else(
                        || "unavailable".to_owned(),
                        |(mix, ev)| format!("{mix}, EV {ev} bb"),
                    )
                };
                format!(
                    "{caption}. Original {}. {heading} {}. Change {}.",
                    cell(0),
                    cell(1),
                    cell(2)
                )
            },
        );
    }
}
