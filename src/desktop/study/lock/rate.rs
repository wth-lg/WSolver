//! An experiment at decision zero. Hand pins and the original spot stay intact.
mod hands;
pub(super) use hands::{Hands, OPEN};
mod outcome;
use super::*;
use crate::desktop::model::schedule_name;
use wsolver::postflop::{
    sharing::Mode,
    update::{Method as ScheduleRule, Schedule},
};

pub(super) struct Input {
    column: usize,
    percent: String,
    original: Option<f64>,
}

impl Input {
    pub(super) fn new(study: &Study) -> Self {
        Self {
            column: 1,
            percent: "50".into(),
            original: outcome::original(study),
        }
    }
}

fn settings(solved: &Solved) -> (ScheduleRule, Mode) {
    match solved.method() {
        Method::Compact(info) => (info.schedule, info.requested),
        Method::Native => (
            Schedule::Stock.into(),
            if solved.tree().spot().isomorphism {
                Mode::Suits
            } else {
                Mode::Physical
            },
        ),
    }
}

pub(super) fn storage(original: &Solved, after: Option<&Solved>) -> String {
    let name = schedule_name(settings(original).0);
    let study = match original.method() {
        Method::Native => "Original Native".to_owned(),
        Method::Compact(_) => format!("Original {:.2} MiB", original.estimate().total_mb),
    };
    let price = after
        .map(|game| {
            let storage = match game.method() {
                Method::Compact(info) if info.storage == Mode::Suits => "shared",
                _ => "separate",
            };
            format!("   ·   Est. {:.2} MiB {storage}", game.estimate().total_mb)
        })
        .unwrap_or_default();
    format!("{study}   ·   Overall rate uses Compact {name}{price}")
}

pub(super) fn solve(
    original: &Solved,
    key: &str,
    target: f64,
    stop: &AtomicBool,
) -> Result<Phase, String> {
    let (method, mode) = settings(original);
    let game = Tree::new(original.tree().spot().clone())?.solve_frequency(
        key,
        target,
        method,
        mode,
        stop,
        |_| {},
    )?;
    let hands = Hands::new(original, &game, key)?;
    let mut result = play::Candidate::new(game, Vec::new(), false);
    result.hands = Some(hands);
    Ok(Phase::Ready(Box::new(result)))
}

impl Editor {
    pub(super) fn overall(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        busy: bool,
    ) -> Option<Task> {
        let s = self.scale();
        let node = &study.decisions[0];
        let spot = study.solved.tree().spot();
        let x = r.left() + 16.;
        let y = r.top();
        let w = r.width() - 32.;
        let slot = |top, h| rect(x, y + top, w, h);
        ui.painter().rect_filled(r, 12, WELL);
        heading(ui, pos2(x, y + 25.), "Opening action", 18. * s, TEXT);
        right(ui, pos2(x + w, y + 25.), "Original", 14. * s, MUTED);
        let reason = if !spot.locks.is_empty() {
            Some("Start from a Study without hand locks. This rate applies to all legal deals.")
        } else if node.actions.len() < 2 {
            Some("Only one opening move. Add a bet size to Study and solve again.")
        } else if spot.root_values || spot.storage != chop_solver::cells::Storage::F32 {
            Some("Choose f32 storage without root values in Study and solve again.")
        } else {
            None
        };
        if let Some(text) = reason {
            note(ui, slot(60., 125.), text, 16. * s, GOLD);
            return None;
        }
        let mut changed = false;
        let step = (202. / node.actions.len() as f32).min(60.);
        for (i, a) in node.actions.iter().enumerate() {
            let (caption, color) = action(a, i);
            let row = slot(53. + i as f32 * step, step - 5.);
            let selected = self.rate.column == i;
            let name = format!("{caption} overall");
            let pick = row.with_max_x(x + w * 0.54);
            if control(ui, pick, &name, selected.then_some(MINT), s) && !selected {
                self.rate.column = i;
                changed = true;
                ui.ctx().request_discard("Update opening action");
            }
            let prior = node.mix.get(i);
            let share = prior
                .copied()
                .map_or_else(|| "—".into(), crate::desktop::study::grid::percent);
            let end = row.right_center();
            right(
                ui,
                end,
                &share,
                14. * s,
                if selected { TEXT } else { MUTED },
            );
            let rail = rect(
                pick.right() + 10.,
                end.y - 3.,
                (w * 0.46 - 98.).max(20.),
                6.,
            );
            ui.painter().rect_filled(rail, 3, LINE);
            if let Some(p) = prior {
                ui.painter().rect_filled(
                    rail.with_max_x(rail.left() + rail.width() * (*p as f32)),
                    3,
                    color,
                );
            }
            readout(
                ui,
                row.with_min_x(rail.left()),
                ("original action", i),
                || {
                    format!(
                        "{caption} original {share}{}",
                        if selected { ". Selected" } else { "" }
                    )
                },
            );
        }
        let head = 53. + step * node.actions.len() as f32 + 13.;
        let row = slot(head, 42.);
        let index = self.rate.column;
        let (action, _) = action(&node.actions[index], index);
        let title = format!("{action} target (%)");
        ui.painter().text(
            row.left_center(),
            Align2::LEFT_CENTER,
            &title,
            fit(ui, &title, 16. * s, w - 128.),
            TEXT,
        );
        let edit = ui.put(
            row.with_min_x(row.right() - 110.),
            TextEdit::singleline(&mut self.rate.percent)
                .id(ui.make_persistent_id("rate percent"))
                .char_limit(24)
                .hint_text("0–100")
                .font(FontId::proportional(18. * s))
                .align(Align2::CENTER_CENTER)
                .margin(Margin::symmetric(6, 3)),
        );
        ui.ctx().accesskit_node_builder(edit.id, |n| {
            n.set_label(format!("{action} target percent across all hands"))
        });
        changed |= edit.changed();
        let width = (w + 6.) / 5.;
        for (i, p) in [0, 25, 50, 75, 100].into_iter().enumerate() {
            let at = rect(x + i as f32 * width, row.bottom() + 12., width - 6., 36.);
            let selected = hundredths(&self.rate.percent) == Some(100 * p);
            if control(ui, at, &format!("{p}%"), selected.then_some(MINT), s) && !selected {
                self.rate.percent = p.to_string();
                changed = true;
                ui.ctx().request_discard("Set range target");
            }
        }
        if changed {
            self.phase = Phase::Draft;
        }
        let foot = r.bottom() - 62.;
        let message = rect(x, row.bottom() + 66., w, foot - row.bottom() - 75.);
        let Some(points) = hundredths(&self.rate.percent) else {
            note(
                ui,
                message,
                "Type 0 to 100 with up to two decimal places, or choose a percentage.",
                15. * s,
                CORAL,
            );
            return None;
        };
        let target = f64::from(points) / 10000.;
        let button = rect(x, foot, w, 42.);
        if let Phase::Ready(c) = &mut self.phase
            && let Some(page) = &mut c.hands
        {
            self.rate.outcome(ui, message, study, &c.solved, &action, s);
            if control(
                ui,
                button.with_max_x(button.center().x - 4.),
                OPEN,
                Some(MINT),
                s,
            ) {
                c.replies = None;
                page.open();
                ui.ctx().request_discard("Show the hands behind the rate");
            }
            if control(
                ui,
                button.with_min_x(button.center().x + 4.),
                "Clear result",
                None,
                s,
            ) {
                self.phase = Phase::Draft;
                ui.ctx().request_discard("Clear rate result");
            }
        } else {
            let guide = if target == 0. {
                format!("No hand can choose {action}. Other moves stay free.")
            } else if target == 1. {
                format!("Every hand will choose {action}. The opponent can adapt.")
            } else {
                format!(
                    "Choose {action} on {:.2}% of legal deals. The solver can vary the mix by hand.",
                    100. * target
                )
            };
            note(ui, message, &guide, 15. * s, MUTED);
            if busy {
                note(ui, button, "Solving…", 15. * s, MUTED);
            } else if control(ui, button, "Solve overall rate", Some(MINT), s) {
                return Some(Task::Rate {
                    key: study.solved.tree().decisions()[0].choices[index]
                        .key
                        .clone(),
                    target,
                });
            }
        }
        None
    }
}
