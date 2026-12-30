//! Price the decisions the learner actually faced, holding the public line
//! and their hand fixed. Never use the simulated opponents or final board.
use super::{Arc, Practice, Screen, Study, key, verb};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use wsolver::table::{Action, sampled::six::flop::Prices};

pub(super) struct Report(Vec<Move>);
struct Move {
    chosen: Action,
    other: Action,
    training: u32,
    sets: [Option<Sample>; 2],
}
struct Sample {
    mine: f64,
    other: f64,
    gap: f64,
    se: Option<f64>,
    effective: f64,
    fallback: bool,
}

pub(super) fn open(h: &Practice, study: Arc<Study>) -> Screen<Report> {
    let hero = h.hero();
    let [a, b] = h.cards(hero).unwrap();
    let id = combo_index(a, b) as u16;
    let line = h.history().to_vec();
    Screen::launch(move |stop| {
        let mut report = Vec::new();
        let mut n = study.plan().tree().root();
        for (actor, chosen) in line {
            if actor == hero {
                let checks = study
                    .price_twice(n.index(), id, stop)?
                    .ok_or("Review stopped.")?;
                let training = checks[0].total.training.counterfactual;
                let i = checks[0].actions.iter().position(|&a| a == chosen).unwrap();
                let other = checks[0].actions[1 - i];
                let sets = checks.map(|p| Sample::read(p, i));
                report.push(Move {
                    chosen,
                    other,
                    training,
                    sets,
                });
            }
            n = n.play(actor, chosen)?;
        }
        Ok(Report(report))
    })
}

impl Sample {
    fn read(p: Prices, i: usize) -> Option<Self> {
        let v = p.total.conditional?;
        let diff = v.difference(i, 1 - i)?;
        Some(Self {
            mine: v.values[i].ticks / 2.,
            other: v.values[1 - i].ticks / 2.,
            gap: diff.ticks / 2.,
            se: diff.standard_error.map(|t| t / 2.),
            effective: v.effective_samples,
            fallback: v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0,
        })
    }
}

impl Move {
    fn grade(&self) -> (&'static str, Color32, &'static str) {
        let weak = |msg| ("No grade", GOLD, msg);
        if self.training < 100 {
            return weak(
                "Too little training. We need at least 100 supporting deals for this decision.",
            );
        }
        let [Some(a), Some(b)] = &self.sets else {
            return weak("This hand rarely reaches this decision. A sample has no estimate.");
        };
        if a.fallback || b.fallback {
            return weak("Some actions used equal chances because training missed them.");
        }
        if [a, b].iter().any(|s| s.effective < 200. || s.se.is_none()) {
            return weak("Each set needs at least 200 effective deals and an error estimate.");
        }
        if [a, b].iter().all(|s| s.gap > 2. * s.se.unwrap()) {
            (
                "Your move ahead",
                MINT,
                "Both sets favored your move by more than two standard errors each.",
            )
        } else if [a, b].iter().all(|s| s.gap < -2. * s.se.unwrap()) {
            (
                "Other move ahead",
                GOLD,
                "Both sets favored the alternative by more than two standard errors each.",
            )
        } else {
            (
                "Too close to grade",
                TEXT,
                "The sets need to agree by more than two standard errors each.",
            )
        }
    }

    fn show(&self, ui: &Ui, r: Rect, i: usize) {
        panel(ui, r);
        let b = r.shrink(21.);
        let pt = |x: f32, y| b.min + vec2(b.width() * x, y);
        let mine = verb(self.chosen);
        let other = verb(self.other);
        let title = format!("{}.  {mine}  vs  {other}", i + 1);
        let (verdict, ink, reason) = self.grade();
        heading(ui, pt(0., 14.), &title, 18., TEXT);
        heading(ui, pt(0., 56.), verdict, 25., ink);
        let mut words = format!("Decision {title}. {verdict}.");
        let cols = [0.32, 0.54, 0.79, 1.];
        label(ui, pt(0., 104.), "Net bb", 14., MUTED);
        for (name, x) in ["Yours", "Other", "Gap", "± SE"].into_iter().zip(cols) {
            right(ui, pt(x, 104.), name, 14., MUTED);
        }
        for (j, set) in self.sets.iter().enumerate() {
            let y = 140. + j as f32 * 67.;
            let label_set = format!("Set {}", j + 1);
            heading(ui, pt(0., y), &label_set, 15., TEXT);
            let Some(s) = set else {
                label(ui, pt(0.23, y), "No estimate", 15., GOLD);
                words.push_str(&format!(" {label_set}. No estimate."));
                continue;
            };
            let values = [
                format!("{:+.3}", s.mine),
                format!("{:+.3}", s.other),
                format!("{:+.3}", s.gap),
                s.se.map_or_else(|| "—".into(), |se| format!("{se:.3}")),
            ];
            for (t, x) in values.iter().zip(cols) {
                right(ui, pt(x, y), t, 15., TEXT);
            }
            let support = format!(
                "{:.0} effective deals{}",
                s.effective,
                if s.fallback {
                    "   ·   Used fallback"
                } else {
                    ""
                }
            );
            label(ui, pt(0., y + 23.), &support, 14., MUTED);
            words.push_str(&format!(
                " {label_set}. {mine} {}, {other} {}, gap {}, standard error {}. {support}.",
                values[0], values[1], values[2], values[3]
            ));
        }
        let trained = format!("{} training deals for this choice", self.training);
        label(ui, pt(0., 267.), &trained, 14., MUTED);
        paragraph(ui, b.with_min_y(pt(0., 302.).y), reason, ink);
        let note = "Gap is yours minus the other move. Standard error (SE) estimates noise in that gap for a fixed strategy.";
        paragraph(ui, b.with_min_y(b.bottom() - 65.), note, MUTED);
        readout(ui, b, ("move review", i), || {
            format!("{words} {trained}. {reason} {note}")
        });
    }
}

impl Report {
    pub(super) fn show(&self, ui: &Ui, row: Rect, left: Rect, right: Rect) -> bool {
        heading(
            ui,
            row.left_center(),
            "Your decisions   ·   Same strategy, fresh deals",
            18.,
            TEXT,
        );
        self.0[0].show(ui, left, 0);
        if let Some(second) = self.0.get(1) {
            second.show(ui, right, 1);
        } else {
            panel(ui, right);
            let b = right.shrink(23.);
            let title = "One choice, many runouts";
            heading(ui, b.min + vec2(0., 17.), title, 22., TEXT);
            let note = "Imagine making each move on thousands of new deals with your two cards and this flop. Each opponent plays their own hand.\n\nNet includes the chips paid before the flop. A positive gap means your move earned more on average. You can still lose this particular hand.\n\nBoth sets use the same trained strategy. More training can change the result.";
            paragraph(ui, b.with_min_y(b.top() + 60.), note, TEXT);
            readout(ui, b, "how to read a review", || format!("{title}. {note}"));
        }
        button(ui, row.with_min_x(row.right() - 140.), "Back to deal", None) || key(ui, Key::Escape)
    }
}
