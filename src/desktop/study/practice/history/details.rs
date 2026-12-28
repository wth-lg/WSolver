//! The exact decision behind one answer. No solver, ranges or other hands are retained.
mod explain;
mod validate;
mod view;
use super::*;
use crate::desktop::model::{Compact, schedule_name};
use wsolver::{
    navigation::{Action, Method},
    play::retry,
    postflop::update::{Method as TrainingMethod, Predictive, Schedule},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    player: usize,
    #[serde(with = "validate::Move")]
    action: Action,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    #[serde(with = "validate::Move")]
    action: Action,
    frequency: f32,
    ev: f32,
    loss: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    line: Vec<Step>,
    #[serde(with = "validate::exact")]
    line_probability: f64,
    start_pot: f32,
    stack: f32,
    choices: Vec<Choice>,
    chosen: usize,
    compact: Option<Compact>,
    locked: bool,
    target: f32,
    #[serde(with = "validate::exact")]
    gap: f64,
}

fn compact(method: &Method) -> Option<Compact> {
    use TrainingMethod::{Predictive as Forecast, Standard};
    let Method::Compact(info) = method else {
        return None;
    };
    Some(match info.schedule {
        Standard(Schedule::Stock) => Compact::Stock,
        Standard(Schedule::Hs15) => Compact::Hs15,
        Standard(Schedule::Hs30) => Compact::Hs30,
        Standard(Schedule::CfrPlus) => Compact::CfrPlus,
        Standard(Schedule::DcfrPlus) => Compact::DcfrPlus,
        Standard(Schedule::Dcfr) => Compact::Dcfr,
        Forecast(Predictive::PcfrPlus) => Compact::PcfrPlus,
        Forecast(Predictive::PdcfrPlus) => Compact::PdcfrPlus,
        Forecast(Predictive::Half) => Compact::Half,
    })
}

fn units(amount: f32) -> &'static str {
    if amount.abs() == 1. {
        "big blind"
    } else {
        "big blinds"
    }
}

impl Choice {
    fn label(&self) -> String {
        let mut name = move_label(&self.action, 0).0;
        if !matches!(self.action.kind, Kind::Check | Kind::Fold) {
            name.push_str(" bb");
        }
        name
    }

    fn spoken_action(&self) -> String {
        let name = move_label(&self.action, 0).0;
        let unit = units(self.action.amount);
        match self.action.kind {
            Kind::Check | Kind::Fold => name,
            Kind::Call => format!("{name} more {unit}"),
            Kind::Bet | Kind::Raise | Kind::AllIn => format!("{name} {unit}"),
        }
    }
}

impl Snapshot {
    pub(super) fn new(study: &Study, index: usize, hand: &Hand, chosen: usize) -> Self {
        let node = &study.decisions[index];
        let tree = study.solved.tree();
        let mut parent = &tree.decisions()[0];
        let mut line = Vec::with_capacity(node.path.len());
        for ((child, _), key) in node.path.iter().zip(&tree.decisions()[index].line) {
            let step = parent.choice(key).expect("validated study path");
            line.push(Step {
                player: parent.player,
                action: step.action,
            });
            parent = &tree.decisions()[*child];
        }
        // Practice actions already price a call as the extra chips, and a raise as the total.
        let choices = node
            .actions
            .iter()
            .enumerate()
            .map(|(i, &action)| Choice {
                action,
                frequency: hand.frequency[i],
                ev: hand.ev[i],
                loss: hand.loss(i),
            })
            .collect();
        Self {
            line,
            line_probability: node.line_probability,
            start_pot: tree.spot().pot,
            stack: tree.spot().stack,
            choices,
            chosen,
            compact: compact(study.solved.method()),
            locked: !tree.spot().locks.is_empty(),
            target: tree.spot().target_exploitability,
            gap: study.gap,
        }
    }

    pub(super) fn feedback(&self, ui: &Ui, r: Rect, grade: Grade) {
        let (verdict, color) = match grade {
            Grade::Missed => ("Target missed · Provisional · Ungraded", GOLD),
            Grade::Close(_) => ("Close · within 0.01 bb", MINT),
            other => other.label(),
        };
        let y = r.top() + 12.;
        let choice = &self.choices[self.chosen];
        let loss = bb(choice.loss.into());
        let locks = if self.locked { "  ·  With locks" } else { "" };
        heading(
            ui,
            pos2(r.left(), y),
            format!("You chose {}  ·  {verdict}{locks}", choice.label()),
            18.,
            color,
        );
        let reason = self.comparison(grade);
        let text = ui
            .painter()
            .layout(reason.clone(), FontId::proportional(15.), TEXT, r.width());
        let bottom = y + 17. + text.size().y;
        ui.painter().galley(pos2(r.left(), y + 17.), text, TEXT);
        announce(ui, r.with_max_y(bottom), "answer", || {
            format!(
                "You chose {}. {verdict}{locks}. Estimated EV loss {loss} {}. {reason} Press R to review this answer.",
                choice.spoken_action(),
                units(choice.loss)
            )
        });
        right(
            ui,
            pos2(r.right(), y),
            format!("Estimated EV loss  {loss} bb"),
            17.,
            TEXT,
        );
        self.table(
            ui,
            r.with_min_y(bottom + 6.).with_max_y(r.bottom() - 44.),
            grade,
            false,
        );
        let reach = line_reach(self.line_probability).replace("   ", "\n");
        ui.painter().text(
            pos2(r.left(), r.bottom() - 18.),
            Align2::LEFT_CENTER,
            &reach,
            fit(ui, &reach, 14., r.width() - 470.),
            MUTED,
        );
    }

    fn table(&self, ui: &Ui, r: Rect, grade: Grade, detailed: bool) -> f32 {
        let start = r.left() + 12.;
        let end = r.right() - 12.;
        let ev = if detailed { end - 130. } else { end };
        let pct = ev - 120.;
        let mix = r.left() + 380.;
        let y = r.top() + 9.;
        label(ui, pos2(start, y), "Action · bb", 14., MUTED);
        right(
            ui,
            pos2(pct, y),
            if detailed {
                "Hand mix"
            } else {
                "Played with this hand"
            },
            14.,
            MUTED,
        );
        right(ui, pos2(ev, y), "Net EV · bb", 14., MUTED);
        if detailed {
            right(ui, pos2(end, y), "Loss vs best · bb", 14., MUTED);
        }
        let tied = self.choices.iter().filter(|c| c.loss == 0.).count() > 1;
        let best = match (grade, tied) {
            (Grade::Missed, true) => "Tied highest estimate",
            (Grade::Missed, false) => "Highest estimate",
            (_, true) => "Tied best EV",
            (_, false) => "Best EV",
        };
        let top = r.top() + if detailed { 28. } else { 21. };
        let height = if detailed {
            48.
        } else {
            ((r.bottom() - top) / self.choices.len() as f32).min(68.)
        };
        let gap = if height < 32. { 1. } else { 4. };
        for (i, c) in self.choices.iter().enumerate() {
            let row = rect(r.left(), top + height * i as f32, r.width(), height - gap);
            let y = row.center().y;
            let chosen = i == self.chosen;
            let radius = if height < 32. { 4 } else { 8 };
            ui.painter()
                .rect_filled(row, radius, if chosen { rgb(25, 60, 64) } else { WELL });
            let offset = if detailed && chosen && c.loss == 0. {
                9.
            } else {
                0.
            };
            if chosen {
                outline(ui, row, radius, MINT);
                label(
                    ui,
                    pos2(start + if detailed { 168. } else { 118. }, y - offset),
                    "Your choice",
                    14.,
                    MINT,
                );
            }
            if c.loss == 0. {
                label(
                    ui,
                    pos2(start + if detailed { 168. } else { 216. }, y + offset),
                    best,
                    14.,
                    TEXT,
                );
            }
            let (name, color) = move_label(&c.action, i);
            let mut value = bb(c.ev.into());
            // Keep different returns distinct even when both round to the same label.
            if self
                .choices
                .iter()
                .any(|other| other.ev != c.ev && bb(other.ev.into()) == value)
            {
                value = c.ev.to_string();
            }
            if c.ev > 0. {
                value.insert(0, '+');
            }
            let frequency = if detailed {
                grid::percent(c.frequency.into())
            } else {
                reach(c.frequency)
            };
            readout(ui, row, ("feedback", i), || {
                let mut text = format!(
                    "{}. Hand mix {frequency}. EV {value} {}.",
                    c.spoken_action(),
                    units(c.ev)
                );
                if chosen {
                    text.push_str(" Your choice.");
                }
                if c.loss == 0. {
                    text.push_str(&format!(" {best}."));
                }
                if detailed {
                    text.push_str(&format!(
                        " Loss vs best {} {}.",
                        bb(c.loss.into()),
                        units(c.loss)
                    ));
                }
                text
            });
            ui.painter().text(
                pos2(start, y),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 16., if detailed { 158. } else { 112. }),
                color,
            );
            let bar = rect(
                mix,
                y - 3.,
                pct - mix - if detailed { 80. } else { 68. },
                6.,
            );
            if bar.width() > 0. {
                ui.painter().rect_filled(bar, 4, LINE);
                if c.frequency > 0. {
                    ui.painter().rect_filled(
                        bar.with_max_x(mix + bar.width() * c.frequency),
                        4,
                        color,
                    );
                }
            }
            right(ui, pos2(pct, y), frequency, 15., TEXT);
            right(ui, pos2(ev, y), value, 15., TEXT);
            if detailed {
                right(
                    ui,
                    pos2(end, y),
                    bb(c.loss.into()),
                    15.,
                    if chosen { MINT } else { TEXT },
                );
            }
        }
        top + height * self.choices.len() as f32
    }
}

// Practice records only unraked cash decisions. A Lower grade records a
// completed target check, even when the live Study no longer exists.
impl Snapshot {
    pub(super) fn retry(&self, row: &Answer) -> Result<retry::Retry, &'static str> {
        use retry::{Method as Rule, Seat};
        let board = row
            .board
            .as_slice()
            .try_into()
            .map_err(|_| "Saved retries need a river decision.")?;
        match row.grade {
            Grade::Missed => return Err("The saved solve missed its target."),
            Grade::Best | Grade::Close(_) => return Err("The saved loss must be over 0.01 bb."),
            Grade::Lower(_) => {}
        }
        if !self.valid(row) {
            return Err("The saved answer and its prices do not match.");
        }
        let method = match self.compact {
            None => Rule::Native,
            Some(Compact::Stock) => Rule::Stock,
            Some(Compact::Hs15) => Rule::Hs15,
            Some(Compact::Hs30) => Rule::Hs30,
            Some(Compact::CfrPlus) => Rule::CfrPlus,
            Some(Compact::DcfrPlus) => Rule::DcfrPlus,
            Some(Compact::Dcfr) => Rule::Dcfr,
            Some(Compact::PcfrPlus) => Rule::PcfrPlus,
            Some(Compact::PdcfrPlus) => Rule::PdcfrPlus,
            Some(Compact::Half) => Rule::Half,
        };
        let line = self
            .line
            .iter()
            .map(|s| retry::Step {
                actor: [Seat::Oop, Seat::Ip][s.player],
                action: s.action,
            })
            .collect();
        let prices = self
            .choices
            .iter()
            .map(|c| retry::Price {
                action: c.action,
                frequency: c.frequency,
                ev: c.ev,
            })
            .collect();
        retry::Retry::practice(
            retry::Decision {
                actor: if row.ip { Seat::Ip } else { Seat::Oop },
                board,
                hand: row.hand,
                prices,
                original: self.chosen,
                gap_pct: self.gap,
                target_pct: self.target.into(),
                stopped: Stop::Target,
                locked: self.locked,
                rake_bb: 0.,
            },
            self.start_pot,
            self.stack,
            line,
            method,
            self.line_probability,
        )
    }
}
