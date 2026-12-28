//! Read-only response to the displayed river strategy.
use super::*;
use crate::desktop::model::schedule_name;
use wsolver::navigation::{Method, Solved, response::Values};

pub(super) struct Report {
    probability: f64,
    seats: [Values; 2],
    hand: Values,
    prices: Vec<Values>,
    locked: bool,
}

pub(super) fn calculate(
    solved: &Solved,
    index: usize,
    cards: [Card; 2],
    stop: &AtomicBool,
) -> Result<Report, String> {
    let result = solved.river_response(index, stop)?;
    let seats = result
        .aggregate
        .ok_or("No compatible deals reach this decision.")?;
    // Study omits blocked and unpriced rows. Identify the physical hand.
    let (row, hand) = result.hands[result.decision.player]
        .iter()
        .enumerate()
        .find(|(_, h)| h.combo.cards == cards)
        .ok_or("This hand is absent from the original range.")?;
    let actions = result
        .actions(row)
        .ok_or("No reported actions for this hand.")?;
    let missing = "No compatible opponent reaches this line against your cards.";
    Ok(Report {
        probability: result.probability,
        seats,
        hand: hand.values.ok_or(missing)?,
        prices: actions.prices.ok_or(missing)?.to_vec(),
        locked: actions.locked,
    })
}

impl Job<Report> {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        study: &Study,
        node: &Decision,
        hand: &Hand,
    ) -> bool {
        self.poll(ui.ctx());
        let p = r.min;
        let busy = self.answer.is_none();
        if check::control(
            ui,
            rect(r.right() - 104., p.y, 104., 36.),
            if busy { "Cancel" } else { "Back" },
            None,
        ) {
            return true;
        }
        heading(
            ui,
            p + vec2(0., 17.),
            "What if my opponent never adjusts?",
            24.,
            TEXT,
        );
        label(
            ui,
            p + vec2(0., 49.),
            "Only one player changes at a time. Neither player sees the other’s cards.",
            15.,
            MUTED,
        );
        let report = match &self.answer {
            Some(Ok(report)) => report,
            other => {
                label(
                    ui,
                    p + vec2(0., 105.),
                    match other {
                        Some(Err(error)) => error.as_str(),
                        _ => "Evaluating the remaining river decisions…",
                    },
                    16.,
                    GOLD,
                );
                return false;
            }
        };
        for (i, c) in hand.cards.iter().chain(&study.board).enumerate() {
            let x = p.x + 39. * i as f32 + if i < 2 { 0. } else { 14. };
            card(ui, rect(x, p.y + 73., 34., 49.), *c);
        }
        let engine = match study.solved.method() {
            Method::Native => "Native".into(),
            Method::Compact(info) => format!("Compact · {}", schedule_name(info.schedule)),
        };
        let source = if study.reopened { "Reopened" } else { "Study" };
        let locks = if study.solved.tree().spot().locks.is_empty() {
            ""
        } else {
            " · Locks apply"
        };
        let met = target_met(study);
        let status = if met {
            "Target met"
        } else {
            "Provisional · Target missed"
        };
        let provenance = format!(
            "{source} · {engine}{locks} · {status} · Gap {} of pot",
            percent(study.gap / 100.)
        );
        let text = |y, s: &str, col| {
            ui.painter().text(
                p + vec2(300., y),
                Align2::LEFT_CENTER,
                s,
                fit(ui, s, 15., 545.),
                col,
            )
        };
        text(85., &provenance, if met { TEXT } else { GOLD });
        text(111., &line_reach(report.probability), MUTED);
        report.summary(ui, p + vec2(0., 140.), node);
        report.table(ui, p + vec2(0., 260.), node, hand);
        false
    }
}

// Mixes are stored in f32. Never present a tiny negative residual as a cost.
fn gain(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.000005 {
        "≈0".into()
    } else {
        delta(x)
    }
}

impl Report {
    fn summary(&self, ui: &Ui, p: Pos2, node: &Decision) {
        let panel = |x, w| {
            ui.painter()
                .rect_filled(rect(p.x + x, p.y, w, 106.), 12, WELL)
        };
        panel(0., 448.);
        panel(460., 386.);
        heading(
            ui,
            p + vec2(16., 23.),
            format!("Your hand   ·   {}", node.position),
            17.,
            TEXT,
        );
        for (x, name, value, color) in [
            (16., "Usual EV", delta(self.hand.profile), TEXT),
            (156., "Best response", delta(self.hand.best_response), TEXT),
            (306., "Extra gain", gain(self.hand.gain()), MINT),
        ] {
            label(ui, p + vec2(x, 54.), name, 14., MUTED);
            ui.painter().text(
                p + vec2(x, 81.),
                Align2::LEFT_CENTER,
                &value,
                fit(ui, &value, 21., 124.),
                color,
            );
        }
        heading(
            ui,
            p + vec2(476., 23.),
            "Extra gain across all hands here",
            17.,
            TEXT,
        );
        for (seat, name) in ["Out of position", "In position"].into_iter().enumerate() {
            let y = 54. + 27. * seat as f32;
            label(ui, p + vec2(476., y), name, 15., MUTED);
            right(
                ui,
                p + vec2(828., y),
                format!("{} bb", gain(self.seats[seat].gain())),
                16.,
                TEXT,
            );
        }
    }

    fn table(&self, ui: &Ui, p: Pos2, node: &Decision, hand: &Hand) {
        ui.painter()
            .rect_filled(rect(p.x, p.y, 846., 214.), 12, WELL);
        label(ui, p + vec2(16., 22.), "Action now", 14., MUTED);
        for (x, title) in [
            (338., "Hand mix"),
            (496., "Usual EV"),
            (655., "Best later"),
            (
                828.,
                if self.locked {
                    "Locked"
                } else {
                    "Cost vs best"
                },
            ),
        ] {
            right(ui, p + vec2(x, 22.), title, 14., MUTED);
        }
        let height = (166. / self.prices.len() as f32).min(48.);
        for (i, price) in self.prices.iter().enumerate() {
            let y = 40. + height * (i as f32 + 0.5);
            ui.painter().hline(
                p.x + 16. ..=p.x + 830.,
                p.y + y - height / 2.,
                Stroke::new(1., LINE),
            );
            let (name, col) = action(&node.actions[i], i);
            label(ui, p + vec2(16., y), name, 16., col);
            right(
                ui,
                p + vec2(338., y),
                percent(hand.frequency[i].into()),
                15.,
                MUTED,
            );
            right(ui, p + vec2(496., y), delta(price.profile), 16., TEXT);
            right(ui, p + vec2(655., y), delta(price.best_response), 16., TEXT);
            let cost = self.hand.best_response - price.best_response;
            let (value, color) = if self.locked {
                ("Fixed mix".into(), GOLD)
            } else if cost == 0. {
                ("0".into(), MINT)
            } else {
                (gain(cost), TEXT)
            };
            right(ui, p + vec2(828., y), value, 16., color);
        }
        let note = if self.locked {
            "Your mix is locked. The rows show hypothetical choices. Your best response must keep that mix."
        } else {
            "Cost vs best is what you give up by choosing that move now, even if you play your best afterward."
        };
        label(
            ui,
            p + vec2(0., 240.),
            "All values are in bb. Zero EV means breaking even from the river start, including chips already paid.",
            15.,
            TEXT,
        );
        label(
            ui,
            p + vec2(0., 266.),
            "After each move, Usual EV follows the solve. Best later adapts at every remaining decision you face.",
            15.,
            MUTED,
        );
        label(ui, p + vec2(0., 292.), note, 15., MUTED);
    }
}
