//! Retry a retained grade, alone or in a Session. Choices keep the solver’s action order.
pub mod scene;

use super::{panel::loss, *};
use chop_solver::tree::Kind;
use history::{
    analysis::{ActionValue, Analysis, Grade},
    batch::Status,
    review::Position,
};
use std::cmp::Reverse;

/// A standalone attempt only remembers the selected action while its grade is open.
#[derive(Default)]
pub struct Single {
    picked: Option<usize>,
}

impl Single {
    pub fn show(&mut self, ctx: &Context, analysis: &Analysis, record: &Record) -> bool {
        let Grade::Graded {
            actions,
            observed_index,
            ev_loss_bb,
            ..
        } = &analysis.grade
        else {
            return true;
        };
        let d = &analysis.decision;
        let modal = Modal::new(Id::unique("review decision retry"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(800., 540.));
                let p = r.min;
                heading(ui, p + vec2(0., 17.), "Decision retry", 23., TEXT);
                if let Outcome::Replayed { hand } = &record.outcome {
                    scene::earlier(ui, p, &hand.streets[..d.street as usize], d);
                }
                if button(
                    ui,
                    rect(r.right() - 152., p.y, 152., 34.),
                    "Back to Review",
                    None,
                ) && !repeating(ui)
                {
                    return true;
                }
                let key = shortcut(ui);
                let question = Question {
                    decision: d,
                    actions,
                    original: *observed_index,
                    recorded: f64::from(*ev_loss_bb),
                };
                ui.painter()
                    .hline(r.x_range(), p.y + 478., Stroke::new(1., LINE));
                label(
                    ui,
                    p + vec2(0., 498.),
                    "Practice only  ·  Your grade, cash results and Session stay unchanged.",
                    15.,
                    TEXT,
                );
                label(
                    ui,
                    p + vec2(0., 525.),
                    "Esc to return to Review",
                    14.,
                    MUTED,
                );
                if let Some((i, _)) = question.show(ui, r, self.picked, key) {
                    self.picked = Some(i);
                } else if self.picked.is_some()
                    && button(
                        ui,
                        rect(r.right() - 152., p.y + 495., 152., 42.),
                        "Try again",
                        Some(MINT),
                    )
                    && !repeating(ui)
                {
                    self.picked = None;
                }
                false
            });
        modal.inner || modal.should_close()
    }
}

pub(super) struct Drill {
    order: Vec<usize>,
    index: usize,
    picked: Option<usize>,
    answered: usize,
    cost: f64,
    recorded: f64,
}

impl Drill {
    pub(super) fn new(report: &Report, subset: Option<&[usize]>) -> Option<Self> {
        let mut order: Vec<_> = report
            .ranked
            .iter()
            .map(|r| r.request_index)
            .filter(|i| subset.is_none_or(|items| items.contains(i)))
            .collect();
        if order.is_empty() {
            return None;
        }
        // Start with the last hand in the list. Keep its streets in order so
        // a river question can't give away the next card on a turn question.
        order.sort_by_key(|&i| {
            let row = &report.rows[i];
            (Reverse(row.hand_index), row.decision_index)
        });
        Some(Self::start(order))
    }

    fn start(order: Vec<usize>) -> Self {
        Self {
            order,
            index: 0,
            picked: None,
            answered: 0,
            cost: 0.,
            recorded: 0.,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        report: &Report,
        records: &[Record],
        back: &str,
    ) -> bool {
        let row = &report.rows[self.order[self.index]];
        let Status::Graded {
            actions,
            observed_index,
            ev_loss_bb,
            ..
        } = &row.status
        else {
            unreachable!("only graded rows are ranked")
        };
        let record = &records[row.hand_index];
        let review = record.review.as_ref().expect("graded hand");
        let d = &review.decisions[row.decision_index];
        let p = r.min;
        heading(ui, p + vec2(0., 17.), "Session retry", 23., TEXT);
        label(
            ui,
            p + vec2(186., 18.),
            format!("Decision {} of {}", self.index + 1, self.order.len()),
            15.,
            MINT,
        );
        if let Outcome::Replayed { hand } = &record.outcome {
            scene::earlier(ui, p, &hand.streets[..d.street as usize], d);
        }
        let key = shortcut(ui);
        if button(ui, rect(r.right() - 152., p.y, 152., 34.), back, None) {
            return true;
        }
        self.footer(ui, r, back);
        let question = Question {
            decision: d,
            actions,
            original: *observed_index,
            recorded: *ev_loss_bb,
        };
        let answer = question.show(ui, r, self.picked, key);
        if self.picked.is_some() {
            let last = self.index + 1 == self.order.len();
            if !last {
                right(
                    ui,
                    pos2(r.right(), p.y + 461.),
                    "Return or Space to advance",
                    13.,
                    MUTED,
                );
            }
            if button(
                ui,
                rect(r.right() - 282., p.y + 495., 126., 42.),
                "Try again",
                None,
            ) {
                self.picked = None;
            } else if button(
                ui,
                rect(r.right() - 144., p.y + 495., 144., 42.),
                if last { "Start over" } else { "Next decision" },
                Some(MINT),
            ) || matches!(key, Some(Key::Enter | Key::Space)) && !last
            {
                if last {
                    *self = Self::start(std::mem::take(&mut self.order));
                } else {
                    self.index += 1;
                    self.picked = None;
                }
            }
        } else if let Some((i, cost)) = answer {
            self.picked = Some(i);
            if self.answered == self.index {
                self.answered += 1;
                self.cost += cost;
                self.recorded += ev_loss_bb;
            }
        }
        false
    }

    fn footer(&self, ui: &Ui, r: Rect, back: &str) {
        let p = r.min;
        ui.painter()
            .hline(r.x_range(), p.y + 478., Stroke::new(1., LINE));
        if self.picked.is_some() {
            readout(
                ui,
                rect(p.x, p.y + 486., 418., 54.),
                "first attempts",
                || {
                    format!(
                        "First attempts only. {} of {} answered. EV loss {}. Recorded {}.",
                        self.answered,
                        self.order.len(),
                        loss(self.cost),
                        loss(self.recorded)
                    )
                },
            );
            label(
                ui,
                p + vec2(0., 502.),
                format!(
                    "First attempts only   ·   {} of {} answered",
                    self.answered,
                    self.order.len()
                ),
                14.,
                MUTED,
            );
            heading(
                ui,
                p + vec2(0., 527.),
                format!(
                    "EV loss   {}     /     Recorded   {}",
                    loss(self.cost),
                    loss(self.recorded)
                ),
                16.,
                TEXT,
            );
        } else {
            let note = if self.answered > self.index {
                "Practice freely. Your first attempt is already counted."
            } else {
                "Only your first attempt counts. You can retry each decision."
            };
            label(ui, p + vec2(0., 510.), note, 15., MUTED);
            readout(ui, rect(p.x, p.y + 494., 545., 32.), "retry rules", || {
                note.into()
            });
            right(
                ui,
                pos2(r.right(), p.y + 510.),
                format!("Esc   ·   {back}"),
                14.,
                MUTED,
            );
        }
    }
}

// The caller owns progression and scoring. A question only borrows the retained menu.
struct Question<'a> {
    decision: &'a Decision,
    actions: &'a [ActionValue],
    original: usize,
    recorded: f64,
}

impl Question<'_> {
    fn show(
        self,
        ui: &mut Ui,
        r: Rect,
        picked: Option<usize>,
        key: Option<Key>,
    ) -> Option<(usize, f64)> {
        let Self {
            decision: d,
            actions,
            original,
            recorded,
        } = self;
        let p = r.min;
        scene::show(ui, p + vec2(0., 54.), &d.prefix());
        let area = rect(p.x + 370., p.y + 54., 430., 408.);
        let name = |i: usize| action(actions[i].kind, actions[i].to_bb, d.observed.to_call_bb);
        let (top, best) = actions
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.ev_bb.total_cmp(&b.ev_bb))
            .expect("graded menu");
        // Match the original grade's f32 subtraction before widening for totals.
        let cost = |i: usize| f64::from(best.ev_bb - actions[i].ev_bb);
        if let Some(choice) = picked {
            let delta = recorded - cost(choice);
            let (title, color) = if delta > 0. {
                (format!("{} less EV loss", loss(delta)), MINT)
            } else if delta < 0. {
                (format!("{} more EV loss", loss(-delta)), GOLD)
            } else {
                ("Same EV loss".into(), TEXT)
            };
            readout(ui, area.with_max_y(area.top() + 75.), "retry loss", || {
                format!(
                    "{title}. Your loss {}. Recorded loss {}.",
                    loss(cost(choice)),
                    loss(recorded)
                )
            });
            heading(ui, area.min + vec2(0., 19.), title, 22., color);
            label(
                ui,
                area.min + vec2(0., 55.),
                format!(
                    "Your loss   {}     ·     Recorded loss   {}",
                    loss(cost(choice)),
                    loss(recorded)
                ),
                15.,
                TEXT,
            );
            feedback(ui, area, actions, choice, Some(original), top, name);
            None
        } else {
            let note = "This retry uses recorded sizes and the graded ranges. No rake. The cash result stays hidden.";
            choices(ui, area, actions, name, key, note).map(|i| (i, cost(i)))
        }
    }
}

pub fn action(kind: Kind, to: f32, price: f64) -> String {
    match kind {
        Kind::Fold => "Fold".into(),
        Kind::Check => "Check".into(),
        Kind::Call => format!("Call {} bb", chips(price as f32)),
        Kind::Bet => format!("Bet {} bb", chips(to)),
        Kind::Raise => format!("Raise to {} bb", chips(to)),
        Kind::AllIn => format!("All-in to {} bb", chips(to)),
    }
}

pub fn choices(
    ui: &Ui,
    r: Rect,
    actions: &[ActionValue],
    name: impl Fn(usize) -> String,
    key: Option<Key>,
    note: &str,
) -> Option<usize> {
    let p = r.min;
    readout(ui, r.with_max_y(p.y + 77.), "retry prompt", || {
        format!("What would you do? Choose an action or press its number key. {note}")
    });
    heading(ui, p + vec2(0., 20.), "What would you do?", 22., TEXT);
    label(
        ui,
        p + vec2(0., 55.),
        "Choose an action or press its number key.",
        15.,
        MUTED,
    );
    let step = (266. / actions.len() as f32).min(74.);
    for (i, a) in actions.iter().enumerate() {
        let n = (i + 1).to_string();
        let b = rect(p.x, p.y + 88. + step * i as f32, r.width(), step - 9.);
        let response = hit(ui, b, ("retry action", i));
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name(i)));
        let hot = response.hovered() || response.has_focus();
        let color = match a.kind {
            Kind::Fold => BLUE,
            Kind::Check | Kind::Call => MINT,
            _ => GOLD,
        };
        ui.painter().rect_filled(
            b,
            9,
            if hot {
                WELL.lerp_to_gamma(color, 0.12)
            } else {
                WELL
            },
        );
        outline(ui, b, 9, if hot { color } else { LINE });
        let k = b.left_center() + vec2(31., 0.);
        ui.painter()
            .rect_filled(Rect::from_center_size(k, vec2(26., 26.)), 6, color);
        ui.painter()
            .text(k, Align2::CENTER_CENTER, &n, bold(15.), INK);
        heading(ui, k + vec2(34., 0.), name(i), 18., TEXT);
        if (response.clicked() && !repeating(ui))
            || key.is_some_and(|k| Some(k) == Key::from_name(&n))
        {
            return Some(i);
        }
    }
    paragraph(ui, r.with_min_y(p.y + 365.), note, MUTED);
    None
}

pub fn feedback(
    ui: &Ui,
    r: Rect,
    actions: &[ActionValue],
    choice: usize,
    original: Option<usize>,
    top: usize,
    name: impl Fn(usize) -> String,
) {
    let best = actions[top].ev_bb;
    let x = r.left();
    let y = r.top() + 100.;
    label(ui, pos2(x + 10., y), "Action", 14., MUTED);
    right(ui, pos2(r.right() - 115., y), "Frequency", 14., MUTED);
    right(ui, pos2(r.right() - 10., y), "EV (bb)", 14., MUTED);
    let step = (204. / actions.len() as f32).min(52.);
    for (i, a) in actions.iter().enumerate() {
        let row = rect(x, y + 18. + i as f32 * step, r.width(), step - 4.);
        let color = if a.ev_bb == best { MINT } else { TEXT };
        ui.painter().rect_filled(
            row,
            6,
            if a.ev_bb == best {
                rgb(25, 60, 62)
            } else {
                WELL
            },
        );
        let tag = match (i == choice, Some(i) == original) {
            (true, true) => "Both",
            (true, _) => "You",
            (_, true) => "Recorded",
            _ => "",
        };
        let mid = row.center().y;
        let action = name(i);
        let frequency = match a.probability * 100. {
            v if v > 0. && v < 0.005 => "<0.01%".into(),
            v if a.probability < 1. && v >= 99.995 => ">99.99%".into(),
            v => format!("{v:.2}%"),
        };
        let ev = format!("{:.4}", a.ev_bb + 0.);
        readout(ui, row, ("retry price", i), || {
            let who = match tag {
                "Both" => " Your choice matches the recording.",
                "You" => " Your choice.",
                "Recorded" => " Recorded choice.",
                _ => "",
            };
            format!("{action}.{who} Frequency {frequency}. EV {ev} bb.")
        });
        label(ui, pos2(x + 10., mid), action, 15., color);
        right(ui, pos2(x + 226., mid), tag, 13., MUTED);
        right(ui, pos2(r.right() - 115., mid), frequency, 14., color);
        right(ui, pos2(r.right() - 10., mid), ev, 15., color);
    }
    let summary = format!("Highest EV   ·   {}   ·   {:.4} bb", name(top), best + 0.);
    let note = "EV is your average net payoff from this street’s start. Frequency shows how often the model plays each action.";
    readout(ui, r.with_min_y(r.top() + 324.), "retry best", || {
        format!("{summary}. {note}")
    });
    heading(ui, pos2(x, r.top() + 339.), summary, 16., MINT);
    paragraph(ui, r.with_min_y(r.top() + 363.), note, MUTED);
}

pub fn shortcut(ui: &Ui) -> Option<Key> {
    if Popup::is_any_open(ui.ctx())
        || ui.ctx().text_edit_focused()
        || !ui.memory(|m| m.allows_interaction(ui.layer_id()))
    {
        return None;
    }
    let focused = ui.ctx().egui_wants_keyboard_input();
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if input.focused
                && modifiers.is_none()
                && !(focused && matches!(key, Key::Enter | Key::Space)) =>
            {
                Some(*key)
            }
            _ => None,
        })
    })
}
