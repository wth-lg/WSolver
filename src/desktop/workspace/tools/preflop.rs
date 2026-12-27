mod results;

use crate::desktop::{fields, model::chips, paint::*};
use eframe::egui::*;
use results::Results;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use wsolver::PreflopSpot;

type Reply = Result<Results, String>;

#[derive(Default)]
pub(super) struct Preflop {
    draft: Draft,
    job: Option<Receiver<Reply>>,
    edited: bool,
    result: Option<Reply>,
}

struct Draft {
    opener: String,
    responder: String,
    stack: String,
    open: String,
    opener_post: String,
    responder_post: String,
    dead: String,
    iterations: String,
    threads: String,
    target: String,
    may_fold: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            opener: "KhKs".into(),
            responder: "AcAh,7d2c".into(),
            stack: "20".into(),
            open: "2.5".into(),
            opener_post: "0".into(),
            responder_post: "1".into(),
            dead: "0.5".into(),
            iterations: "2000".into(),
            threads: "8".into(),
            target: "0.05".into(),
            may_fold: false,
        }
    }
}

impl Draft {
    fn spot(&self) -> Result<PreflopSpot, String> {
        let number = |s: &str, name: &str| {
            s.trim()
                .parse()
                .map_err(|_| format!("Enter a number for {name}."))
        };
        let range = |s: &str, name: &str| match s.trim() {
            "" => Err(format!("Enter the {name} range or use * for all hands.")),
            "*" => Ok(None),
            value => Ok(Some(value.to_owned())),
        };
        let spot = PreflopSpot {
            opener_range: range(&self.opener, "opener")?,
            responder_range: range(&self.responder, "responder")?,
            stack: number(&self.stack, "stack")?,
            open: number(&self.open, "raise size")?,
            opener_posted: number(&self.opener_post, "opener post")?,
            responder_posted: number(&self.responder_post, "responder post")?,
            dead: number(&self.dead, "dead money")?,
            opener_may_fold: self.may_fold,
            max_iterations: self
                .iterations
                .trim()
                .parse()
                .map_err(|_| "Enter a whole number of iterations from 1 to 100,000.")?,
            target_exploitability: number(&self.target, "the target gap")?,
            threads: self
                .threads
                .trim()
                .parse()
                .ok()
                .filter(|n| (1..=8).contains(n))
                .ok_or("Choose 1 to 8 threads.")?,
            max_seconds: Some(15.),
        };
        if !spot.target_exploitability.is_finite() || spot.target_exploitability < 0. {
            return Err(
                "Enter a target of zero or more, as a percentage of the starting pot.".into(),
            );
        }
        spot.validate()?;
        Ok(spot)
    }

    fn edit(&mut self, ui: &mut Ui, r: Rect) -> Result<bool, String> {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let half = (w - 10.) / 2.;
        let extra = (r.height() - 524.).clamp(0., 160.) / 8.;
        heading(ui, pos2(x, y + 15.), "Spot in bb", 18., TEXT);
        if button(
            ui,
            rect(r.right() - 112., y, 112., 30.),
            "Load example",
            None,
        ) {
            *self = Self::default();
            ui.ctx().request_discard("Load example");
            return Ok(true);
        }
        let mut changed = false;
        let mut error = None;
        let mut field = |r: Rect, title: &str, text: &mut String, multi: bool| {
            label(ui, r.left_top() - vec2(0., 13.), title, 13., MUTED);
            changed |= fields::input(ui, r, title, text, multi);
            if text.len() > fields::INLINE_BYTES {
                text.clear();
                error = Some(format!(
                    "{title} was cleared. Paste at most 32 KiB per field."
                ));
            }
        };
        let h = 48. + extra;
        let mut top = y + 56.;
        field(rect(x, top, w, h), "Opener range", &mut self.opener, true);
        top += h + 26.;
        field(
            rect(x, top, w, h),
            "Responder range",
            &mut self.responder,
            true,
        );
        top += h;
        let hint = top + 15.;
        top += 50. + extra;
        for ((a, left), (b, right)) in [
            (
                ("Effective stack", &mut self.stack),
                ("Raise to", &mut self.open),
            ),
            (
                ("Opener post", &mut self.opener_post),
                ("Responder post", &mut self.responder_post),
            ),
            (
                ("Dead money", &mut self.dead),
                ("Threads (1–8)", &mut self.threads),
            ),
            (
                ("Max iterations", &mut self.iterations),
                ("Target (% pot)", &mut self.target),
            ),
        ] {
            field(rect(x, top, half, 32.), a, left, false);
            field(rect(x + half + 10., top, half, 32.), b, right, false);
            top += 54. + extra;
        }
        label(
            ui,
            pos2(x, hint),
            "AKs:0.5 for half weight  ·  * for all",
            13.,
            MUTED,
        );
        changed |= ui
            .put(
                rect(x, top - 17., w, 24.),
                Checkbox::new(&mut self.may_fold, "Allow opener to fold"),
            )
            .changed();
        label(
            ui,
            pos2(x, r.bottom() - 61.),
            "15 s limit  ·  Gap uses starting pot",
            13.,
            MUTED,
        );
        error.map_or(Ok(changed), Err)
    }
}

impl Preflop {
    fn poll(&mut self) {
        let Some(rx) = &self.job else { return };
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("The solve stopped. Check the inputs and try again.".into())
            }
        };
        self.job = None;
        if !self.edited {
            self.result = Some(reply);
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.poll();
        let setup = body.with_max_x(body.left() + (body.width() * 0.26).clamp(262., 340.));
        let rest = body.with_min_x(setup.right() + gap);
        let info = rest.with_min_x(rest.right() - (body.width() * 0.29).clamp(292., 396.));
        let main = rest.with_max_x(info.left() - gap);
        for r in [setup, main, info] {
            panel(ui, r);
        }
        let setup = setup.shrink(14.);
        let main = main.shrink(14.);
        let info = info.shrink(14.);
        let edit = self.draft.edit(ui, setup);
        // Any edit retires the current reply, even if the original text is restored.
        if edit != Ok(false) {
            self.result = edit.err().map(Err);
            self.edited = true;
        }
        let solve = setup.with_min_y(setup.bottom() - 42.);
        if self.job.is_some() {
            let status = if self.edited {
                "Finishing previous solve…"
            } else {
                "Solving on this Mac…"
            };
            heading(ui, solve.left_center(), status, 15., GOLD);
        } else if button(ui, solve, "Solve preflop", Some(MINT)) {
            match self.draft.spot() {
                Err(error) => self.result = Some(Err(error)),
                Ok(spot) => {
                    let (tx, rx) = mpsc::channel();
                    self.result = None;
                    self.edited = false;
                    self.job = Some(rx);
                    let ctx = ui.ctx().clone();
                    thread::spawn(move || {
                        let _ = tx.send(Results::solve(spot));
                        ctx.request_repaint();
                    });
                }
            }
        }
        let message = match &mut self.result {
            Some(Ok(result)) => return result.show(ui, main, info),
            Some(Err(s)) if s.len() > 115 => (
                "Check the ranges",
                "Separate hands with commas and use weights from 0 to 1.",
                CORAL,
            ),
            Some(Err(s)) => ("Check the spot", s.as_str(), CORAL),
            None if self.edited => (
                "Inputs changed",
                "Solve preflop to see the new frequencies and values for all three decisions.",
                GOLD,
            ),
            None => (
                "Try the example",
                "Load the example and solve kings against aces and seven-deuce. Choose Respond, then pick 72o to inspect its shove frequency.",
                GOLD,
            ),
        };
        guide(ui, main, info, message);
    }
}

const STEPS: [&str; 3] = ["1  Open", "2  Respond", "3  Face shove"];

fn guide(ui: &Ui, main: Rect, info: Rect, (title, help, color): (&str, &str, Color32)) {
    heading(ui, main.min + vec2(0., 18.), "Follow the action", 22., TEXT);
    let step = (main.height() - 64.) / 3.;
    let steps = [
        "Raise to the total shown, including the opener’s post. With folding off, every hand in the opening range raises.",
        "The responder can fold or move all in. Their post already counts toward the effective stack.",
        "The opener can call the difference or fold. Folding loses the raise above the opener’s original post.",
    ];
    for (i, explanation) in steps.iter().enumerate() {
        let row = rect(
            main.left(),
            main.top() + 60. + step * i as f32,
            main.width(),
            step - 9.,
        );
        ui.painter().rect_filled(row, 10, WELL);
        heading(ui, row.min + vec2(14., 25.), STEPS[i], 17., MINT);
        paragraph(
            ui,
            row.shrink(14.).with_min_y(row.top() + 48.),
            explanation,
            TEXT,
        );
    }
    heading(ui, info.min + vec2(0., 18.), title, 18., color);
    paragraph(ui, info.with_min_y(info.top() + 46.), help, TEXT);
    let primer = [
        (
            "What counts as a post?",
            "Include blinds and antes. The stack includes these chips. Dead money comes from folded players.",
        ),
        (
            "How to read the values",
            "EV starts after posts. Folding immediately is worth zero. Only the two ranges you enter are modeled.",
        ),
        (
            "Solve quality",
            "The gap measures exploitability as a percentage of the starting pot. More iterations may reduce it.",
        ),
    ];
    for (i, (title, copy)) in primer.iter().enumerate() {
        let y = info.top() + 166. + i as f32 * ((info.height() - 166.) / 3.);
        heading(ui, pos2(info.left(), y), title, 15., MINT);
        paragraph(ui, info.with_min_y(y + 19.), copy, MUTED);
    }
}
