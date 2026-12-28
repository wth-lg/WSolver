//! The exact decision behind one answer. No solver, ranges or other hands are retained.
mod validate;
use super::*;
use crate::desktop::model::{Compact, schedule_name};
use wsolver::{
    navigation::{Action, Method},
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

impl Choice {
    fn spoken_action(&self) -> String {
        let name = move_label(&self.action, 0).0;
        match self.action.kind {
            Kind::Check | Kind::Fold => name,
            Kind::Call => format!("{name} more big blinds"),
            Kind::Bet | Kind::Raise | Kind::AllIn => format!("{name} big blinds"),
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
        heading(ui, pos2(r.left(), y), verdict, 18., color);
        let choice = &self.choices[self.chosen];
        let loss = bb(choice.loss.into());
        announce(ui, r.with_max_y(y + 15.), "answer", || {
            format!(
                "You chose {}. {verdict}. EV loss {loss} big blinds. Press R to review this answer.",
                choice.spoken_action()
            )
        });
        right(
            ui,
            pos2(r.right(), y),
            format!("EV loss  {loss} bb"),
            17.,
            TEXT,
        );
        self.table(
            ui,
            r.with_min_y(y + 15.).with_max_y(r.bottom() - 44.),
            false,
        );
        let reach = line_reach(self.line_probability).replace("   ", "\n");
        ui.painter().text(
            pos2(r.left() + 188., r.bottom() - 18.),
            Align2::LEFT_CENTER,
            &reach,
            fit(ui, &reach, 14., r.width() - 470.),
            MUTED,
        );
    }

    pub(super) fn show(&self, ui: &mut Ui, r: Rect, answer: &Answer, back: &str) {
        let p = r.min;
        heading(ui, p + vec2(0., 17.), "Answer details", 23., TEXT);
        let (grade, ink) = match answer.grade {
            Grade::Missed => ("Provisional · Ungraded", GOLD),
            Grade::Close(_) => ("Close · within 0.01 bb", MINT),
            grade => grade.label(),
        };
        heading(ui, p + vec2(199., 17.), grade, 17., ink);
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
            node.set_modal();
            node.set_label("Answer details");
        });
        if button(ui, rect(r.right() - 158., p.y, 158., 35.), back, None) && !repeating(ui) {
            ui.close();
        }

        let mut path = format!("{} start", answer.street());
        let mut paid = [0.; 2];
        for &Step { player, action } in &self.line {
            paid[player] = action.amount;
            let actor = ["OOP", "IP"][player];
            let name = move_label(&action, 0).0;
            path.push_str(&format!("   ›   {actor} {name}"));
            if action.amount > 0. {
                path.push_str(" bb");
            }
        }
        readout(ui, r.with_max_y(p.y + 77.), "answer summary", || {
            format!(
                "{grade}. {path}. {}. Press Escape to return.",
                line_reach(self.line_probability)
            )
        });
        let reach = ui.painter().text(
            pos2(r.right(), p.y + 55.),
            Align2::RIGHT_CENTER,
            line_reach(self.line_probability),
            FontId::proportional(14.),
            TEXT,
        );
        ui.painter().text(
            p + vec2(0., 55.),
            Align2::LEFT_CENTER,
            &path,
            fit(ui, &path, 15., reach.left() - p.x - 16.),
            MUTED,
        );
        self.cards(
            ui,
            r.with_min_y(p.y + 77.).with_max_y(p.y + 186.),
            answer,
            paid,
        );

        let table = r.with_min_y(p.y + 205.).with_max_y(r.bottom() - 128.);
        let bottom = self.table(ui, table, true);
        let note = mix_note(self.choices.iter().map(|c| (c.action, c.frequency, c.ev)))
            .unwrap_or_default();
        let mix =
            format!("Hand mix is how often the solver plays each move with these cards.  {note}");
        ui.painter().text(
            pos2(p.x, bottom + 14.),
            Align2::LEFT_CENTER,
            &mix,
            fit(ui, &mix, 15., r.width()),
            TEXT,
        );
        label(
            ui,
            pos2(p.x, bottom + 35.),
            "Line reach is how often both players take this path from street start, across all possible hands.",
            15.,
            MUTED,
        );
        label(
            ui,
            pos2(p.x, bottom + 56.),
            gap_note(self.locked),
            15.,
            MUTED,
        );
        label(
            ui,
            pos2(p.x, bottom + 77.),
            "EV is net payoff from street start against this strategy. Loss compares each move with the best EV before rounding.",
            15.,
            MUTED,
        );

        let method = self.compact.map_or_else(
            || "Native".to_owned(),
            |s| format!("Compact · {}", schedule_name(s.schedule())),
        );
        let locks = if self.locked {
            "With locks"
        } else {
            "No locks"
        };
        let (status, color) = if matches!(answer.grade, Grade::Missed) {
            ("Target missed · Excluded from totals", GOLD)
        } else {
            ("Target met", MINT)
        };
        let gap = if !self.gap.is_finite() || self.gap < 0. {
            "Gap unavailable".to_owned()
        } else {
            format!("Gap {}% pot", bb(self.gap))
        };
        let y = r.bottom() - 17.;
        ui.painter()
            .hline(r.x_range(), y - 21., Stroke::new(1., LINE));
        label(
            ui,
            pos2(p.x, y),
            format!(
                "{method}   ·   {locks}   ·   {gap}   ·   Target {}% pot",
                chips(self.target)
            ),
            14.,
            MUTED,
        );
        right(ui, pos2(r.right(), y), status, 14., color);
        readout(ui, r.with_min_y(bottom), "answer context", || {
            format!(
                "{mix} EV is net from street start. Loss compares each move with the best EV. {method}. {locks}. {status}. {gap}. Target {}% pot.",
                chips(self.target)
            )
        });
    }

    fn cards(&self, ui: &Ui, r: Rect, answer: &Answer, paid: [f32; 2]) {
        ui.painter().rect_filled(r, 10, WELL);
        let p = r.min + vec2(16., 19.);
        for (offset, name, cards) in [
            (0., "Board", answer.board.as_slice()),
            (300., "Your hand", &answer.hand[..]),
        ] {
            label(ui, p + vec2(offset, 0.), name, 14., MUTED);
            for (i, &c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(p.x + offset + i as f32 * 53., p.y + 17., 46., 61.),
                    c,
                );
            }
        }
        let seat = p + vec2(456., 0.);
        label(ui, seat, answer.position(), 14., MUTED);
        heading(
            ui,
            seat + vec2(0., 31.),
            format!(
                "Pot  {} bb",
                display_chips(self.start_pot + paid[0] + paid[1])
            ),
            18.,
            TEXT,
        );
        label(
            ui,
            seat + vec2(0., 62.),
            format!(
                "{} bb behind",
                display_chips(self.stack - paid[usize::from(answer.ip)])
            ),
            15.,
            TEXT,
        );
        let price = self
            .choices
            .iter()
            .find(|c| c.action.kind == Kind::Call)
            .map_or_else(
                || "Free to check".to_owned(),
                |c| format!("{} bb to call", display_chips(c.action.amount)),
            );
        readout(ui, r, "answer cards", || {
            format!(
                "The board shows {}. You hold {}. {}. Pot {} big blinds. {} behind. {price}.",
                card_names(&answer.board),
                card_names(&answer.hand),
                answer.position(),
                display_chips(self.start_pot + paid[0] + paid[1]),
                display_chips(self.stack - paid[usize::from(answer.ip)])
            )
        });
        ui.painter().text(
            r.right_center() - vec2(18., 0.),
            Align2::RIGHT_CENTER,
            &price,
            fit(ui, &price, 18., 218.),
            MINT,
        );
    }

    fn table(&self, ui: &Ui, r: Rect, detailed: bool) -> f32 {
        let start = r.left() + 12.;
        let end = r.right() - 12.;
        let ev = if detailed { end - 164. } else { end };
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
        right(ui, pos2(ev, y), "EV · bb", 14., MUTED);
        if detailed {
            right(ui, pos2(end, y), "Loss vs best · bb", 14., MUTED);
        }
        let tied = self.choices.iter().filter(|c| c.loss == 0.).count() > 1;
        let top = r.top() + if detailed { 28. } else { 21. };
        let height = ((r.bottom() - top) / self.choices.len() as f32).min(68.);
        let gap = if height < 32. { 1. } else { 4. };
        for (i, c) in self.choices.iter().enumerate() {
            let row = rect(r.left(), top + height * i as f32, r.width(), height - gap);
            let y = row.center().y;
            let chosen = i == self.chosen;
            let radius = if height < 32. { 4 } else { 8 };
            ui.painter()
                .rect_filled(row, radius, if chosen { rgb(25, 60, 64) } else { WELL });
            if chosen {
                outline(ui, row, radius, MINT);
                label(ui, pos2(start + 118., y), "Your choice", 14., MINT);
            }
            let best = if tied {
                "Tied for highest EV"
            } else {
                "Highest measured EV"
            };
            if c.loss == 0. {
                label(ui, pos2(start + 216., y), best, 14., TEXT);
            }
            let (name, color) = move_label(&c.action, i);
            readout(ui, row, ("feedback", i), || {
                let mut text = format!(
                    "{}. Hand mix {}. EV {} big blinds.",
                    c.spoken_action(),
                    reach(c.frequency),
                    bb(c.ev.into())
                );
                if chosen {
                    text.push_str(" Your choice.");
                }
                if c.loss == 0. {
                    text.push_str(&format!(" {best}."));
                }
                if detailed {
                    text.push_str(&format!(" Loss vs best {} big blinds.", bb(c.loss.into())));
                }
                text
            });
            ui.painter().text(
                pos2(start, y),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 16., 112.),
                color,
            );
            let bar = rect(mix, y - 3., pct - mix - 68., 6.);
            ui.painter().rect_filled(bar, 4, LINE);
            if c.frequency > 0. {
                ui.painter()
                    .rect_filled(bar.with_max_x(mix + bar.width() * c.frequency), 4, color);
            }
            right(ui, pos2(pct, y), reach(c.frequency), 15., TEXT);
            right(ui, pos2(ev, y), bb(c.ev.into()), 15., TEXT);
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
