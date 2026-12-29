//! Compare replies at one exact child of the displayed decision.
mod changes;
mod holding;
use super::*;
use crate::desktop::study::grid::percent;
use holding::Holding;
use wsolver::navigation::Next;

pub(super) const OPEN: &str = "See replies";
pub(super) const RETURN: &str = "Back to changes";
const BACK: &str = "Back to comparison";

struct Mix {
    reach: f64,
    frequencies: Vec<f64>,
}

struct Samples {
    all: Option<Mix>,
    holding: Option<Mix>,
}

fn measure(solved: &Solved, index: usize, hand: &Holding) -> Result<Samples, String> {
    let line = solved.distribution(index)?;
    Ok(Samples {
        holding: line.as_ref().and_then(|d| hand.measure(d)),
        all: line.map(|d| Mix {
            reach: d.probability,
            frequencies: d.actions.into_iter().map(|a| a.probability).collect(),
        }),
    })
}

struct Branch {
    index: usize,
    title: String,
    mixes: Result<[Samples; 2], String>,
}

pub(super) struct Page {
    branches: Vec<Branch>,
    hand: Holding,
    selected: usize,
    focus: bool,
    detail: Option<changes::Detail>,
    previous: Option<compare::Selection>,
    returning: Option<usize>,
    provisional: bool,
}

pub(super) fn offer(
    ui: &Ui,
    r: Rect,
    study: &Study,
    locked: &Solved,
    (index, name): (usize, &str),
    s: f32,
) -> Option<Page> {
    let node = &study.solved.tree().decisions()[index];
    let mut options = node
        .choices
        .iter()
        .filter_map(|choice| match choice.next {
            Next::Decision(child) => Some((choice, child)),
            _ => None,
        })
        .peekable();
    options.peek()?;
    if !control(ui, rect(r.left() + 240., r.top(), 142., 34.), OPEN, None, s) {
        return None;
    }
    let hand = Holding::new(study, node.player, name)?;
    let mut selected = None;
    let branches = options
        .enumerate()
        .map(|(i, (choice, child))| {
            let targeted = index == 0
                && locked
                    .opening_rate()
                    .is_some_and(|r| r.column == choice.column);
            if targeted || (choice.action.amount > 0. && selected.is_none()) {
                selected = Some(i);
            }
            let (name, _) = action(&choice.action, choice.column);
            let mixes = measure(&study.solved, child, &hand)
                .and_then(|before| Ok([before, measure(locked, child, &hand)?]));
            Branch {
                index: child,
                title: format!("After {name}"),
                mixes,
            }
        })
        .collect();
    ui.ctx().request_discard("Compare replies");
    let provisional = [&*study.solved, locked]
        .iter()
        .any(|s| !matches!(s.solution().stopped, wsolver::Stop::Target));
    Some(Page {
        branches,
        hand,
        selected: selected.unwrap_or(0),
        focus: true,
        detail: None,
        previous: None,
        returning: None,
        provisional,
    })
}

impl Page {
    pub(super) fn inspecting(&self) -> bool {
        self.previous.is_some()
    }

    pub(super) fn inspect(&mut self, view: &mut compare::Selection, study: &Study) -> bool {
        let Some(cards) = self.detail.as_ref().and_then(|d| d.opened) else {
            return false;
        };
        let index = self.branches[self.selected].index;
        let child = compare::Selection::named(study, index, &cards.map(card_name).concat());
        self.previous = Some(std::mem::replace(view, child));
        true
    }

    pub(super) fn resume(&mut self, view: &mut compare::Selection) {
        if let Some(previous) = self.previous.take() {
            *view = previous;
        }
    }

    pub(super) fn close_detail(&mut self) -> bool {
        if let Some(detail) = self.detail.take() {
            self.returning = Some(detail.column);
            true
        } else {
            false
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        study: &Study,
        locked: &Solved,
        s: f32,
    ) -> bool {
        if let Some(detail) = &mut self.detail {
            return detail.show(ui, r, study, s);
        }
        if let Some(column) = self.returning.take() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("Inspect change", column))));
        }
        let x = r.left();
        let y = r.top();
        let w = r.width();
        heading(ui, pos2(x, y + 22.), "How do they respond?", 24. * s, TEXT);
        for (i, c) in study.board.iter().enumerate() {
            card(ui, rect(r.right() - 450. + i as f32 * 42., y, 36., 50.), *c);
        }
        let back = control(ui, rect(r.right() - 212., y, 212., 42.), BACK, None, s);
        let start = &study.decisions[self.branches[0].index];
        let path = start.path[..start.path.len() - 1]
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>()
            .join(" › ");
        let path = if path.is_empty() {
            "Street start"
        } else {
            &path
        };
        let status = if self.provisional {
            "   ·   Provisional results"
        } else {
            ""
        };

        let step = ((w + 8.) / self.branches.len() as f32).min(209.);
        if self.focus && !ui.is_sizing_pass() {
            ui.memory_mut(|m| {
                m.request_focus(ui.make_persistent_id(&self.branches[self.selected].title))
            });
            self.focus = false;
        }
        for (i, b) in self.branches.iter().enumerate() {
            if control(
                ui,
                rect(x + i as f32 * step, y + 84., step - 8., 40.),
                &b.title,
                (i == self.selected).then_some(MINT),
                s,
            ) {
                self.selected = i;
                ui.ctx().request_discard("Change reply");
            }
        }
        let branch = &self.branches[self.selected];
        let d = &study.decisions[branch.index];
        let info = format!(
            "{path}   ·   {} to act   ·   Pot {} bb   ·   Amounts in bb{status}",
            d.position,
            display_chips(d.pot)
        );
        ui.painter().text(
            pos2(x, y + 62.),
            Align2::LEFT_CENTER,
            &info,
            fit(ui, &info, 14. * s, w - 12.),
            if self.provisional { GOLD } else { MUTED },
        );
        readout(ui, rect(x, y + 48., w, 28.), "reply path", || info.clone());
        let Ok(samples) = &branch.mixes else {
            note(
                ui,
                rect(x, y + 164., w, 110.),
                "The solver could not measure legal deals on this line. Try another action.",
                16. * s,
                GOLD,
            );
            return back;
        };
        self.hand.switch(ui, pos2(x, y + 144.), s);
        if self.hand.selected && !self.hand.available() {
            note(
                ui,
                rect(x, y + 230., w, 80.),
                "This hand has no compatible opponent at the street start. Choose All hands.",
                16. * s,
                GOLD,
            );
            return back;
        }
        let mixes = samples.each_ref().map(|sample| {
            if self.hand.selected {
                sample.holding.as_ref()
            } else {
                sample.all.as_ref()
            }
        });
        let reach = |i: usize| mixes[i].map_or(0., |v| v.reach);
        let rate = format!(
            "Deals here   ·   {} original   ·   {} with rules",
            percent(reach(0)),
            percent(reach(1))
        );
        right(ui, pos2(r.right(), y + 163.), &rate, 15. * s, MUTED);
        readout(
            ui,
            rect(x + 406., y + 140., w - 406., 42.),
            "reply reach",
            || rate.clone(),
        );
        let panel = rect(x, y + 196., w, 336.);
        ui.painter().rect_filled(panel, 14, WELL);
        let before = x + w * 0.49;
        let after = x + w * 0.76;
        let end = r.right() - 22.;
        let compare = mixes.iter().all(Option::is_some);
        heading(
            ui,
            pos2(x + 22., y + 224.),
            if compare { "Explore replies" } else { "Reply" },
            15. * s,
            MUTED,
        );
        for (edge, label, color) in [
            (before, "Original", TEXT),
            (after, "With rules", MINT),
            (end, "Change", MUTED),
        ] {
            right(ui, pos2(edge, y + 224.), label, 15. * s, color);
        }
        let h = 274. / d.actions.len() as f32;
        for (i, a) in d.actions.iter().enumerate() {
            let top = y + 250. + h * i as f32;
            let center = top + h * 0.5 - 6.;
            let (label, color) = action(a, i);
            if compare {
                let area = rect(x + 13., center - 19., w * 0.24, 38.);
                if changes::button(ui, area, i, &label, color, s) {
                    self.detail = Some(changes::Detail::new(
                        study,
                        locked,
                        branch.index,
                        i,
                        self.hand.filter(),
                        self.provisional,
                    ));
                    ui.ctx().request_discard("See changes by hand");
                }
            } else {
                ui.painter().text(
                    pos2(x + 22., center),
                    Align2::LEFT_CENTER,
                    &label,
                    fit(ui, &label, 19. * s, w * 0.235),
                    color,
                );
            }
            let values = mixes.map(|m| m.map(|v| v.frequencies[i]));
            let cells = values.map(|v| v.map_or_else(|| "No deals".into(), percent));
            for (j, edge) in [before, after].into_iter().enumerate() {
                let ink = if values[j].is_none() {
                    MUTED
                } else if j == 0 {
                    TEXT
                } else {
                    MINT
                };
                right(ui, pos2(edge, center), &cells[j], 18. * s, ink);
                if let Some(p) = values[j] {
                    let width = 0.205 * w;
                    let bar = rect(edge - width, center + 18., width, 5.);
                    ui.painter().rect_filled(bar, 3, LINE);
                    if p > 0. {
                        ui.painter().rect_filled(
                            bar.with_max_x(bar.left() + width * p as f32),
                            3,
                            ink,
                        );
                    }
                }
            }
            let change = match values {
                [Some(a), Some(b)] if a == b => "0.00 pp".to_owned(),
                [Some(a), Some(b)] if (b - a).abs() < 0.00005 => {
                    if b < a {
                        "down <0.01 pp".into()
                    } else {
                        "up <0.01 pp".into()
                    }
                }
                [Some(a), Some(b)] => format!("{:+.2} pp", 100. * (b - a)),
                _ => "—".into(),
            };
            right(ui, pos2(end, center), &change, 17. * s, TEXT);
            readout(
                ui,
                rect(x + w * 0.26, top, w * 0.74, h),
                ("reply", i),
                || {
                    format!(
                        "{label}. Original {}. With rules {}. Change {change}.",
                        cells[0], cells[1]
                    )
                },
            );
        }
        let exact;
        let help: &str = match mixes {
            [Some(_), None] if self.hand.selected => {
                "This hand never takes this line with the rules. Choose All hands to see whether others do."
            }
            [None, None] if self.hand.selected => {
                "This hand never reaches this point in either solve. Try a different action or choose All hands."
            }
            [None, Some(_)] if self.hand.selected => {
                "Only the rules bring this hand here. The original strategy has no reply to compare."
            }
            [Some(_), Some(_)] if self.hand.selected => {
                exact = self.hand.explain();
                &exact
            }
            [None, None] => {
                "This decision never comes up in either solve. Pick another action to compare replies."
            }
            [Some(_), None] => {
                "No deals reach this point with the rules. There is no reply to compare."
            }
            [None, Some(_)] => {
                "Only the new rules reach this point. The original solve has no reply to compare."
            }
            _ => {
                "“Deals here” counts how often play reaches this point from the street start. The table shows how often they take each action once here. Changes are in percentage points (pp)."
            }
        };
        note(
            ui,
            rect(x + 4., y + 549., w - 8., 70.),
            help,
            15. * s,
            if mixes.iter().all(Option::is_some) {
                MUTED
            } else {
                GOLD
            },
        );
        back
    }
}
