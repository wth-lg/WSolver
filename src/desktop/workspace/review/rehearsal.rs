//! A fresh single choice. Only explicit reveal asks Review for the recorded action.
mod compare;
mod refine;

use super::{session::retry, *};
use history::{
    analysis::{self, ActionValue, Analysis},
    review::{Observed, Prefix},
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Rehearsal {
    job: Option<Receiver<Result<Question, String>>>,
    screen: Option<Screen>,
    check: refine::Check,
}

pub(super) enum GradeView<'a> {
    New,
    Working,
    Unavailable,
    Ready(&'a Analysis),
}

enum Screen {
    Solving,
    Failed(String),
    Ready(Question),
}

struct Question {
    index: usize,
    prefix: Prefix,
    practice: analysis::PracticeReport,
    picked: Option<usize>,
    revealed: bool,
    comparing: bool,
}

impl Rehearsal {
    pub fn busy(&self) -> bool {
        self.job.is_some() || self.check.busy()
    }

    pub fn start(&mut self, ctx: &Context, index: usize, prefix: Prefix, ranges: [String; 2]) {
        if ranges.iter().any(|r| r.trim().is_empty()) {
            self.screen = Some(Screen::Failed(
                "Enter both street-start ranges in Review. Include your exact cards in your range."
                    .into(),
            ));
        } else {
            let (tx, rx) = mpsc::channel();
            self.job = Some(rx);
            self.screen = Some(Screen::Solving);
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let assumptions = analysis::Assumptions::starter(ranges);
                let result = analysis::rehearse(&prefix, &assumptions).map(|practice| Question {
                    index,
                    prefix,
                    practice,
                    picked: None,
                    revealed: false,
                    comparing: false,
                });
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
        ctx.request_discard("Hide the hand history");
    }

    pub fn close(&mut self) {
        // Native solves cannot stop mid-call. Keep their slot until the reply drains.
        self.check.close();
        self.screen = None;
    }

    fn poll(&mut self) {
        self.check.poll();
        let Some(rx) = &self.job else { return };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Solve stopped. Try smaller ranges.".into()),
        };
        self.job = None;
        if self.screen.is_some() {
            self.screen = Some(match result {
                Ok(question) => Screen::Ready(question),
                Err(reason) => Screen::Failed(reason),
            });
        }
    }

    pub fn show<'a, 'g>(
        &mut self,
        ctx: &Context,
        request: &mut Option<usize>,
        recorded: impl FnOnce(usize) -> (&'a Observed, GradeView<'g>),
    ) -> bool {
        self.poll();
        let Some(screen) = &mut self.screen else {
            return false;
        };
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("practice review decision"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(800., 540.));
                if let Screen::Ready(question) = screen && question.comparing {
                    let (_, grade) = recorded(question.index);
                    let back = match grade {
                        GradeView::Ready(g) => compare::show(ui, r, question, g, &mut self.check),
                        GradeView::Working => {
                            let status = "Grading the recorded action…";
                            let note = "Your grade will also appear in Review. Going back keeps the solve running.";
                            heading(ui, r.min + vec2(0., 178.), status, 22., TEXT);
                            label(ui, r.min + vec2(0., 218.), note, 16., MUTED);
                            readout(ui, rect(r.left(), r.top() + 156., r.width(), 87.), "practice grading", || format!("{status} {note}"));
                            button(ui, rect(r.left(), r.top() + 264., 174., 40.), "Back to answer", None) && !repeating(ui)
                        }
                        GradeView::Unavailable | GradeView::New => true,
                    };
                    if back {
                        self.check.stop();
                        question.comparing = false;
                        ui.ctx().request_discard("Back to practice feedback");
                    }
                    return false;
                }
                let p = r.min;
                heading(ui, p + vec2(0., 17.), "Practice decision", 23., TEXT);
                label(ui, p + vec2(222., 18.), "Fresh solve   ·   Native   ·   No rake", 15., MINT);
                let back = if matches!(screen, Screen::Solving) { "Cancel" } else { "Back to Review" };
                readout(ui, rect(p.x, p.y, 602., 38.), "practice title", || "Practice decision. Fresh solve. Native. No rake.".into());
                if button(ui, rect(r.right() - 152., p.y, 152., 34.), back, None) && !repeating(ui) {
                    return true;
                }
                match screen {
                    Screen::Ready(question) => question.show(ui, r, request, recorded),
                    Screen::Solving => {
                        heading(ui, p + vec2(0., 180.), "Solving from the start of the street…", 21., TEXT);
                        let budget = "Target gap 0.1% of pot   ·   Up to 2,000 iterations or 15 seconds of training";
                        label(ui, p + vec2(0., 222.), budget, 15., MUTED);
                        let note = "Cancel discards this result. The current solve finishes in the background.";
                        label(ui, p + vec2(0., 266.), note, 15., MUTED);
                        readout(ui, rect(p.x, p.y + 160., 660., 134.), "practice progress", || format!("Solving from the start of the street. {budget}. {note}"));
                    }
                    Screen::Failed(reason) => {
                        heading(ui, p + vec2(0., 160.), "Practice unavailable", 21., GOLD);
                        paragraph(ui, rect(p.x, p.y + 192., 640., 220.), reason.as_str(), TEXT);
                        readout(ui, rect(p.x, p.y + 145., 640., 267.), "practice error", || format!("Practice unavailable. {reason}"));
                    }
                }
                false
            });
        let dismiss = modal.should_close();
        if dismiss
            && let Screen::Ready(q) = screen
            && q.comparing
        {
            self.check.stop();
            q.comparing = false;
            ctx.request_discard("Back to practice feedback");
        } else if modal.inner || dismiss {
            self.close();
            ctx.request_discard("Return to Review");
        }
        true
    }
}

fn price_gap(value: f32) -> String {
    if value > 0. && value < 0.001 {
        "<0.001 bb".into()
    } else {
        format!("{value:.3} bb")
    }
}

impl Question {
    fn show<'a, 'g>(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        request: &mut Option<usize>,
        recorded: impl FnOnce(usize) -> (&'a Observed, GradeView<'g>),
    ) {
        let p = r.min;
        let d = &self.prefix;
        retry::scene::show(ui, p + vec2(0., 54.), d);
        let area = rect(p.x + 370., p.y + 54., 430., 408.);
        let footer = p + vec2(0., 478.);
        ui.painter()
            .hline(r.x_range(), footer.y, Stroke::new(1., LINE));
        let actions = &self.practice.actions;
        let name = |i: usize| retry::action(actions[i].kind, actions[i].to_bb, d.to_call());
        let Some(choice) = self.picked else {
            self.picked = retry::choices(
                ui,
                area,
                actions,
                name,
                retry::shortcut(ui),
                "We use your street-start ranges. Only earlier bets and raises can add sizes to this menu.",
            );
            let rule = "Bet half the pot or raise by half the pot after calling, up to the stack. Up to two raises on this street.";
            let info = "Practice keeps your Session unchanged. After reveal, you can also grade the hand in Review.";
            readout(
                ui,
                rect(footer.x, footer.y, r.width(), 62.),
                "practice model",
                || format!("{rule} {info}"),
            );
            label(ui, footer + vec2(0., 22.), rule, 15., TEXT);
            label(ui, footer + vec2(0., 49.), info, 14., MUTED);
            return;
        };
        let (top, best) = actions
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.ev_bb.total_cmp(&b.ev_bb))
            .unwrap();
        let loss = |i: usize| price_gap(best.ev_bb - actions[i].ev_bb);
        heading(
            ui,
            area.min + vec2(0., 19.),
            format!("You chose {}", name(choice)),
            21.,
            TEXT,
        );
        label(
            ui,
            area.min + vec2(0., 55.),
            format!(
                "EV loss against the best choice here   ·   {}",
                loss(choice)
            ),
            15.,
            MINT,
        );
        readout(
            ui,
            area.with_max_y(area.top() + 75.),
            "practice price",
            || {
                format!(
                    "You chose {}. EV loss against the best choice here. {}.",
                    name(choice),
                    loss(choice)
                )
            },
        );
        let mut original = None;
        if self.revealed {
            let (step, grade) = recorded(self.index);
            if step.fits(d.big_blind_cents) && step.seat == d.hero_seat() {
                original = actions
                    .iter()
                    .position(|a| a.kind == step.kind && a.to_bb == step.to_bb as f32);
            }
            if let Some(i) = original {
                readout(
                    ui,
                    rect(footer.x, footer.y, 586., 62.),
                    "recorded price",
                    || format!("Recorded. {}. EV loss in this model. {}.", name(i), loss(i)),
                );
                heading(
                    ui,
                    footer + vec2(0., 31.),
                    format!(
                        "Recorded   ·   {}     /     EV loss in this model   {}",
                        name(i),
                        loss(i)
                    ),
                    16.,
                    TEXT,
                );
            } else {
                let recorded = if step.fits(d.big_blind_cents) {
                    retry::action(step.kind, step.to_bb as f32, d.to_call())
                } else {
                    // Avoid rounding an unrepresentable recorded wager to a menu size.
                    format!(
                        "{:?} · {:.0} cents paid",
                        step.kind,
                        step.amount_bb * d.big_blind_cents as f64
                    )
                };
                let info = "Outside this menu. There’s no comparable loss here.";
                readout(
                    ui,
                    rect(footer.x, footer.y, 586., 62.),
                    "recorded price",
                    || format!("Recorded. {recorded}. {info}"),
                );
                heading(
                    ui,
                    footer + vec2(0., 21.),
                    format!("Recorded   ·   {recorded}"),
                    16.,
                    TEXT,
                );
                label(ui, footer + vec2(0., 48.), info, 14., GOLD);
            }
            if matches!(grade, GradeView::Ready(_) | GradeView::New) {
                let fresh = matches!(grade, GradeView::New);
                if button(
                    ui,
                    rect(r.right() - 192., p.y + 492., 192., 42.),
                    if fresh {
                        "Grade & compare"
                    } else {
                        "Compare models"
                    },
                    Some(BLUE),
                ) && !repeating(ui)
                {
                    if fresh {
                        *request = Some(self.index);
                    }
                    self.comparing = true;
                    ui.ctx().request_discard("Compare practice and grade");
                }
            } else {
                let tip = if matches!(grade, GradeView::Working) {
                    "Grading… You can return to Review while it runs."
                } else {
                    "No grade. See Review for details."
                };
                let space = rect(r.right() - 205., p.y + 488., 205., 50.);
                paragraph(ui, space, tip, MUTED);
                readout(ui, space, "grade first", || tip.into());
            }
        } else {
            let message = "Different sizes and raise limits can change EVs from a prior grade.";
            readout(
                ui,
                rect(footer.x, footer.y, 554., 62.),
                "practice note",
                || message.into(),
            );
            label(ui, footer + vec2(0., 31.), message, 15., MUTED);
            if button(
                ui,
                rect(r.right() - 216., p.y + 492., 216., 42.),
                "Reveal recorded action",
                Some(BLUE),
            ) && !repeating(ui)
            {
                self.revealed = true;
            }
        }
        retry::feedback(ui, area, actions, choice, original, top, name);
    }
}
