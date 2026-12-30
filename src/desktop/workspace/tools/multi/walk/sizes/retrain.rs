//! A fresh reference and each same-count alternative within one resource budget.
use super::*;
use std::sync::Mutex;
use wsolver::three::physical::sizing::{Activity, Batch, Outcome, Ranking};

pub(super) enum Run {
    Working(Job<Batch>, Arc<Mutex<Option<Activity>>>),
    Stopped(String),
    Ready(Box<Batch>, Ranking, Option<usize>),
}

impl Run {
    pub(super) fn new(ui: &Ui, s: &Study, menu: &Menu, count: usize) -> Self {
        if s.memory_mib == 0 {
            return Self::Stopped("The open result leaves less than 1 full MiB for a second solver. Raise Memory in Solver or choose a smaller study.".into());
        }
        let (s, menu, ctx) = (s.clone(), menu.clone(), ui.ctx().clone());
        let progress = Arc::new(Mutex::new(None));
        let view = progress.clone();
        match Job::start(ctx.clone(), move |cancel, _| {
            menu.compare_batch(&s, count, cancel, |p| {
                *view.lock().unwrap() = Some(p);
                ctx.request_repaint();
            })
        }) {
            Ok(job) => Self::Working(job, progress),
            Err(e) => Self::Stopped(e),
        }
    }
    pub(super) fn finished(&self) -> bool {
        matches!(self, Self::Ready(..))
    }
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        step: &Step,
        node: Node<'_>,
        limit: usize,
        menu: &Menu,
    ) -> Exit {
        if let Self::Working(job, _) = self
            && let Some(answer) = job.poll()
        {
            *self = match answer {
                Ok(c) => match c.comparison.rank(0.) {
                    Ok(r) => Self::Ready(Box::new(c), r, None),
                    Err(e) => Self::Stopped(e.into()),
                },
                Err(_) if job.stopping() => Self::Stopped("Your setup is still here. Choose Back to sizes to try again or change the number of sizes.".into()),
                Err(e) => Self::Stopped(e),
            };
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to sizes")));
            ui.ctx().request_discard("Read the size comparison");
        }
        if let Self::Ready(c, _, selected) = self
            && let Some(i) = *selected
        {
            match detail::show(ui, r, step, node, &c.comparison, i, menu) {
                Exit::Back => {
                    *selected = None;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("adapted", i))));
                    ui.ctx().request_discard("Return to the compared sizes");
                }
                other => return other,
            }
            return Exit::Stay;
        }
        panel(ui, r);
        let r = r.shrink(20.);
        let (x, y) = (r.left(), r.top());
        let escape = ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let b = rect(r.right() - 166., y, 166., 38.);
        if let Self::Working(job, status) = self {
            if button(
                ui,
                b,
                if job.stopping() {
                    "Stopping…"
                } else {
                    "Stop comparison"
                },
                None,
            ) || escape
            {
                job.stop();
                ui.ctx().request_discard("Stop after current work");
            }
            let (count, portion, status) = match *status.lock().unwrap() {
                None => (
                    "Preparing comparison".to_owned(),
                    0.,
                    "Checking which games fit in memory…".to_owned(),
                ),
                Some(Activity::Serial(p)) => {
                    let detail = p.measurement.map_or_else(
                        || "Preparing game…".to_owned(),
                        |m| {
                            format!(
                                "Round {}   ·   Largest gain {:.4}% of pot",
                                m.round, m.worst_pct
                            )
                        },
                    );
                    (
                        format!("Solving game {} of {}", p.index + 1, p.total),
                        p.index as f32 / p.total as f32,
                        detail,
                    )
                }
                Some(Activity::Parallel {
                    completed,
                    total,
                    limit: games,
                }) => (
                    format!("{completed} of {total} games complete"),
                    completed as f32 / total as f32,
                    format!("Solving up to {games} games together"),
                ),
            };
            heading(ui, pos2(x, y + 19.), &count, 23., TEXT);
            let strip = rect(x, y + 63., r.width(), 7.);
            ui.painter().rect_filled(strip, 4, WELL);
            if portion > 0. {
                ui.painter()
                    .rect_filled(strip.with_max_x(x + r.width() * portion), 4, MINT);
            }
            label(ui, pos2(x, y + 104.), &status, 16., MINT);
            let note = format!(
                "Each game starts fresh so all three players can adjust. The comparison shares up to {limit} MiB alongside your open study. Each game has its own accuracy check."
            );
            paragraph(
                ui,
                rect(x, y + 137., r.width().min(640.), 89.),
                &note,
                MUTED,
            );
            readout(ui, rect(x, y, r.width() - 180., 219.), "retraining", || {
                format!("{count}. {status}. {note}")
            });
            return Exit::Stay;
        }
        if button(ui, b, "Back to sizes", None) || escape {
            return Exit::Back;
        }
        match self {
            Self::Stopped(reason) => {
                heading(ui, pos2(x, y + 19.), "Comparison stopped", 23., TEXT);
                paragraph(
                    ui,
                    rect(x, y + 68., r.width().min(630.), 233.),
                    &*reason,
                    MUTED,
                );
                readout(ui, r, "stopped", || format!("Comparison stopped. {reason}"));
            }
            Self::Ready(c, rank, selected) => {
                if let Some(i) = results(ui, r, step, c, rank) {
                    *selected = Some(i);
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to results")));
                    ui.ctx().request_discard("Compare every seat");
                }
            }
            _ => unreachable!(),
        }
        Exit::Stay
    }
}

pub(super) fn delta(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if v.abs() < 0.01 {
        "≈ 0".into()
    } else if v > 0. {
        format!("+{}", value(v))
    } else {
        value(v)
    }
}

fn results(ui: &Ui, r: Rect, step: &Step, batch: &Batch, rank: &Ranking) -> Option<usize> {
    let c = &batch.comparison;
    let (x, y, w) = (r.left(), r.top(), r.width());
    let title = format!("After everyone adapts   ·   Seat {}", c.seat + 1);
    heading(ui, pos2(x, y + 20.), &title, 23., TEXT);
    for (i, &card_id) in step.board.iter().enumerate() {
        card(ui, rect(x + 402. + i as f32 * 36., y, 30., 42.), card_id);
    }
    let how = if batch.limit == 1 {
        "One game at a time".into()
    } else {
        format!("Up to {} games at once", batch.limit)
    };
    let storage = format!("{:.1} MiB estimated", batch.peak_bytes as f64 / 1048576.);
    let info = rect(r.right() - 373., y, 191., 42.);
    right(ui, info.right_top() + vec2(0., 10.), &how, 14., BLUE);
    right(
        ui,
        info.right_bottom() - vec2(0., 10.),
        &storage,
        14.,
        MUTED,
    );
    readout(ui, info, "comparison resources", || {
        format!("{how}. {storage} for solving these games.")
    });
    let msg = match rank.outcome {
        Outcome::OffTarget => "Accuracy target missed. Treat this order as provisional.".into(),
        Outcome::Unplayed => {
            "Some strategies never reach this spot. No reliable comparison.".into()
        }
        Outcome::Close => "Too close to separate the top two.".into(),
        Outcome::Single => "One alternative to the original game.".into(),
        Outcome::Ahead(i) => format!(
            "{} bb leads among the smaller sets.",
            list(&c.rows[i].sizes)
        ),
    };
    let side = format!(
        "Original return   {} bb",
        value(c.reference.kept.values[c.seat].policy)
    );
    deal::fit(
        ui,
        rect(x, y + 56., w - 279., 26.),
        &msg,
        17.,
        if matches!(rank.outcome, Outcome::Ahead(_)) {
            MINT
        } else {
            GOLD
        },
    );
    right(ui, pos2(r.right(), y + 69.), &side, 16., TEXT);
    let note = "Overall change counts every deal. Change here counts only deals that reach this spot. Pick a row to compare all three seats.";
    label(ui, pos2(x, y + 104.), note, 14., MUTED);
    readout(ui, rect(x, y, w - 170., 118.), "size verdict", || {
        format!(
            "{title}. Board {}. {msg} {side}. {note}",
            card_names(&step.board)
        )
    });
    let pos = |f: f32, y| pos2(x + f * w, y);
    let h = y + 145.;
    heading(ui, pos(0.014, h), "Keep (bb)", 14., MUTED);
    for (d, s) in [
        (0.42, "Return (bb)"),
        (0.589, "Overall change (bb)"),
        (0.771, "Change here (bb)"),
        (0.984, "Max gain (bb)"),
    ] {
        right(ui, pos(d, h), s, 14., MUTED);
    }
    let height = ((r.height() - 235.) / rank.order.len() as f32).min(70.);
    for (j, &i) in rank.order.iter().enumerate() {
        let row = &c.rows[i];
        let diff = c.difference(i).unwrap();
        let line = rect(x, y + 162. + j as f32 * height, w, height - 4.);
        let mid = line.center().y;
        let leader = rank.outcome == Outcome::Ahead(i);
        let click = hit(ui, line, ("adapted", i));
        ui.painter().rect_filled(
            line,
            8,
            if click.hovered() {
                rgb(36, 49, 66)
            } else if leader {
                rgb(24, 57, 61)
            } else {
                WELL
            },
        );
        if click.has_focus() {
            outline(ui, line, 8, TEXT);
        }
        heading(ui, pos2(x + 10., mid - 1.), "›", 20., BLUE);
        let amounts = list(&row.sizes);
        deal::fit(
            ui,
            rect(x + 29., mid - 12., w * 0.251, 24.),
            &amounts,
            15.,
            if leader { MINT } else { TEXT },
        );
        let result = value(row.kept.values[c.seat].policy);
        let change = delta(diff.from_start[c.seat]);
        let cond = diff
            .conditional
            .map_or_else(|| "Unplayed".to_owned(), delta);
        let gain = value(row.largest_gain());
        for (d, s) in [
            (0.42, &result),
            (0.589, &change),
            (0.771, &cond),
            (0.984, &gain),
        ] {
            right(ui, pos(d, mid), s, 15., TEXT);
        }
        let title = if row.sizes.is_empty() {
            "Inspect passive moves".into()
        } else {
            format!("Inspect {amounts} bb")
        };
        let description = format!(
            "Keep {amounts}. Return {result} bb. Change {change} bb. Change here {cond}. Max gain {gain} bb."
        );
        click.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
        ui.ctx()
            .accesskit_node_builder(click.id, |n| n.set_description(description.clone()));
        if click.clicked() {
            return Some(i);
        }
    }
    let lead = rank.lead.map_or_else(
        || "No runner-up".into(),
        |v| format!("Top two differ by {} bb", value(v)),
    );
    let rule = format!(
        "{lead}    ·    Largest gain across all games {} bb",
        value(rank.largest_gain)
    );
    let help = "Max gain is how much one player can improve alone within the rules. It sets a comparison threshold, with no guarantee of equilibrium.";
    let foot = r.with_min_y(r.bottom() - 64.);
    heading(ui, foot.left_top() + vec2(0., 12.), &rule, 15., TEXT);
    paragraph(ui, foot.with_min_y(foot.top() + 29.), help, MUTED);
    readout(ui, foot, "resolution", || format!("{rule}. {help}"));
    None
}
