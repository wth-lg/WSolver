use super::*;
mod list;
mod repeat;

#[derive(Default)]
pub(super) struct Browse {
    row: Option<usize>,
    share: bool,
    view: View,
}

const RETRY_MISSES: &str = "Retry misses";
const RETRY_HAND: &str = "Retry hand";
const REVIEW_HAND: &str = "Review answer";

#[derive(Default)]
enum View {
    #[default]
    List,
    Details(Box<history::Answer>),
    Retry,
    Repeating(repeat::Round),
    Returning(&'static str),
}

impl Browse {
    pub(super) fn take_retry(&mut self) -> Option<usize> {
        if let View::Repeating(set) = &self.view {
            return set.current();
        }
        if !matches!(self.view, View::Retry) {
            return None;
        }
        self.view = View::Returning(RETRY_HAND);
        self.row
    }

    pub(super) fn review(&mut self, ui: &Ui) -> bool {
        let (closed, target) = match &self.view {
            View::Details(answer) => (answer.review(ui, "Back to results", None), REVIEW_HAND),
            View::Repeating(set) if set.current().is_none() => (set.review(ui), RETRY_MISSES),
            _ => return false,
        };
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |n| n.set_hidden());
        if closed {
            self.view = View::Returning(target);
            ui.ctx().request_discard("Return to the selected question");
        }
        true
    }

    fn open_answer(&mut self, ui: &Ui, r: Rect, study: &Study, picks: &[Pick], misses: usize) {
        let Some(pick) = self.row.and_then(|row| picks.get(row)) else {
            return;
        };
        let control =
            |name: &'static str, offset: f32, shortcut: &'static str, hint: &'static str| {
                let target = rect(r.right() - offset, r.bottom() - 38., 164., 38.);
                let response = button_response(ui, target, name, None);
                response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
                ui.ctx()
                    .accesskit_node_builder(response.id, |n| n.set_keyboard_shortcut(shortcut));
                response.on_hover_text(hint).clicked() && !repeating(ui)
            };
        let details = control(
            REVIEW_HAND,
            326.,
            "R",
            "Press R for the board, betting line and action values. Escape returns to results.",
        );
        let retry = control(
            RETRY_HAND,
            502.,
            "T",
            "Press T to play these cards again. The answer stays hidden until you choose.",
        );
        let repeat = misses > 0
            && control(
                RETRY_MISSES,
                678.,
                "M",
                "Press M to retry every first attempt with a loss over 0.01 bb, in order.",
            );
        if let View::Returning(focus) = self.view {
            // The parent modal would otherwise close on an Escape repeat.
            ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Escape);
            });
            if !ui.input(|i| i.key_down(Key::Escape))
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                self.view = View::List;
            }
        } else if repeat || (misses > 0 && shortcut(ui) == Some(Key::M)) {
            self.view = View::Repeating(repeat::Round::new(picks));
        } else if retry || shortcut(ui) == Some(Key::T) {
            self.view = View::Retry;
        } else if details || shortcut(ui) == Some(Key::R) {
            let hand = &study.decisions[pick.node].hands[pick.hand];
            self.view = View::Details(Box::new(history::Answer::capture(
                study,
                pick.node,
                hand,
                pick.action,
                pick.grade,
            )));
            ui.ctx().request_discard("Review the selected question");
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pick {
    pub(super) node: usize,
    pub(super) hand: usize,
    pub(super) action: usize,
    pub(super) grade: Grade,
}

struct Cost {
    blinds: f64,
    share: f64,
}

impl Pick {
    fn cost(self, study: &Study) -> Option<Cost> {
        let blinds = f64::from(self.grade.loss()?);
        let pot = f64::from(study.decisions[self.node].pot);
        Some(Cost {
            blinds,
            share: 100. * blinds / pot,
        })
    }
}

fn percent(value: f64) -> String {
    if value > 0. && value < 0.01 {
        "<0.01%".into()
    } else {
        format!("{value:.2}%")
    }
}

impl Drill {
    pub(super) fn results(&self, ui: &Ui, r: Rect, study: &Study, browse: &mut Browse) -> bool {
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(15.), "Drill complete", 25., TEXT);
        let losses = self.picks.iter().filter_map(|p| p.cost(study));
        let count = losses.clone().count();
        let status = format!("{} answered    ·    {count} graded", self.picks.len());
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            &status,
            16.,
            if count == 0 { GOLD } else { MINT },
        );
        readout(ui, r.with_max_y(r.top() + 34.), "drill result", || {
            format!("Drill complete. {status}")
        });
        if count == 0 {
            heading(ui, at(80.), "Target missed", 21., GOLD);
            let message =
                "This solve missed its accuracy goal. Your answers have no grade or EV cost.";
            label(ui, at(115.), message, 15., TEXT);
            readout(
                ui,
                rect(r.left(), r.top() + 64., r.width(), 72.),
                "ungraded drill",
                || message.into(),
            );
        } else {
            let total: f64 = losses.clone().map(|l| l.blinds).sum();
            let sum: f64 = losses.clone().map(|l| l.share).sum();
            let misses = losses.filter(|l| l.blinds > f64::from(CLOSE)).count();
            let threshold = format!("Over {CLOSE} bb");
            let stats = [
                (
                    "Average EV loss",
                    format!("{} bb", bb(total / count as f64)),
                ),
                ("Average loss · % of pot", percent(sum / count as f64)),
                (threshold.as_str(), format!("{misses} of {count}")),
            ];
            for (i, (name, text)) in stats.iter().enumerate() {
                let slot = tile(
                    rect(r.left(), r.top() + 51., r.width(), 78.),
                    i,
                    stats.len(),
                );
                ui.painter().rect_filled(slot, 10, WELL);
                label(ui, slot.min + vec2(15., 21.), name, 14., MUTED);
                heading(ui, slot.min + vec2(15., 51.), text, 20., TEXT);
                readout(ui, slot, ("drill stat", i), || format!("{name}. {text}"));
            }
            let message = format!(
                "Total EV loss   {} bb.   Each percentage uses the pot before your move.",
                bb(total)
            );
            ui.painter().text(
                at(151.),
                Align2::LEFT_CENTER,
                &message,
                fit(ui, &message, 14., r.width()),
                MUTED,
            );
            readout(
                ui,
                rect(r.left(), r.top() + 134., r.width(), 32.),
                "drill cost",
                || message.clone(),
            );
            let area = rect(r.left(), r.top() + 171., r.width(), 282.);
            browse.show(ui, area, study, &self.picks);
            browse.open_answer(ui, r, study, &self.picks, misses);
        }
        let note = "Only first attempts count here. Session and History include retries.";
        label(ui, at(r.height() - 68.), note, 14., MUTED);
        readout(
            ui,
            rect(r.left(), r.bottom() - 83., r.width(), 30.),
            "first attempts",
            || note.into(),
        );
        button(
            ui,
            rect(r.right() - 150., r.bottom() - 38., 150., 38.),
            "Play again",
            Some(MINT),
        )
    }
}
