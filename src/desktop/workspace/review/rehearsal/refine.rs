//! A second pass can change a hand's estimated price. Keep both starter
//! results intact until the player closes the practice question.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) const GOAL: f64 = 0.001;
type Pair = (analysis::PracticeReport, Box<Analysis>);

struct Job {
    cancel: Arc<AtomicBool>,
    grading: Arc<AtomicBool>,
    done: Receiver<Result<Pair, String>>,
}

#[derive(Default)]
pub(super) struct Check {
    job: Option<Job>,
    result: Option<Result<Pair, String>>,
    selected: bool,
}

impl Check {
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn start(&mut self, ctx: &Context, grade: &Analysis) {
        let ranges = ["oop_range", "ip_range"]
            .map(|key| grade.spot[key].as_str().expect("graded range").to_owned());
        let mut settings = analysis::Assumptions::starter(ranges);
        settings.target_exploitability = Some(GOAL);
        settings.max_iterations = Some(20_000);
        let decision = grade.decision.clone();
        let (send, done) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let grading = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            grading: grading.clone(),
            cancel: cancel.clone(),
            done,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let solve = || {
                // Finish one tree before allocating the other.
                let practice = analysis::rehearse(&decision.prefix(), &settings)
                    .map_err(|e| format!("Practice. {e}"))?;
                if cancel.load(Ordering::Acquire) {
                    return Err("Stopped.".into());
                }
                grading.store(true, Ordering::Release);
                ctx.request_repaint();
                let grade = analysis::grade(&decision, &settings)?;
                if let analysis::Grade::NoGrade { reason } = &grade.grade {
                    return Err(format!("Grade. {reason}"));
                }
                Ok((practice, Box::new(grade)))
            };
            let _ = send.send(solve());
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let result = match job.done.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The worker stopped unexpectedly.".into()),
        };
        if !job.cancel.load(Ordering::Acquire) {
            self.selected = true;
            self.result = Some(result);
        }
        self.job = None;
    }

    pub fn stop(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Release);
        }
        if matches!(self.result, Some(Err(_))) {
            self.result = None;
        }
        self.selected = false;
    }

    pub fn close(&mut self) {
        self.stop();
        self.result = None;
    }

    pub fn selected(&self) -> Option<&Pair> {
        self.result
            .as_ref()
            .filter(|_| self.selected)?
            .as_ref()
            .ok()
    }

    pub fn controls(&mut self, ui: &mut Ui, r: Rect, grade: &Analysis) -> bool {
        let p = r.min;
        let place = rect(r.right() - 340., p.y, 168., 36.);
        let notice = if let Some(job) = &self.job {
            if job.cancel.load(Ordering::Acquire) {
                let text = "Stopping check…";
                label(ui, place.left_center(), text, 15., MUTED);
                readout(ui, place, "stopping check", || text.into());
                return false;
            }
            let stages = if job.grading.load(Ordering::Acquire) {
                [
                    ("Practice", "Target reached", MINT),
                    ("Grade", "Solving…", BLUE),
                ]
            } else {
                [("Practice", "Solving…", MINT), ("Grade", "Waiting", MUTED)]
            };
            for (i, (name, status, color)) in stages.into_iter().enumerate() {
                let tile = rect(p.x + 348. * i as f32, p.y + 249., 334., 80.);
                ui.painter().rect_filled(tile, 9., WELL);
                label(ui, tile.min + vec2(16., 22.), name, 15., MUTED);
                heading(ui, tile.min + vec2(16., 53.), status, 18., color);
                readout(ui, tile, ("check stage", i), || format!("{name}. {status}"));
            }
            Some((
                "Checking both models at 0.001% of pot",
                "Up to 20,000 iterations or 15 seconds of training per model. Stopping discards the check after the current solve finishes.",
                "Stop check",
            ))
        } else if let Some(Err(why)) = &self.result {
            Some((
                "The tighter check couldn’t finish",
                why.as_str(),
                "Use starter results",
            ))
        } else {
            None
        };
        if let Some((title, detail, action)) = notice {
            heading(ui, p + vec2(0., 147.), title, 22., TEXT);
            let height = if self.busy() { 62. } else { 172. };
            paragraph(ui, rect(p.x, p.y + 178., 685., height), detail, TEXT);
            let note = "Your Review grade, practice answer and Session stay unchanged.";
            label(ui, p + vec2(0., 381.), note, 15., MINT);
            readout(
                ui,
                rect(p.x, p.y + 120., 700., height + 58.),
                "checking models",
                || format!("{title}. {detail} {note}"),
            );
            if button(ui, rect(p.x, p.y + 420., 190., 40.), action, None) && !repeating(ui) {
                self.close();
                ui.ctx().request_discard("Show starter prices");
            }
            return true;
        }
        let caption = if self.result.is_none() {
            "Check at 0.001%"
        } else if self.selected {
            "Show 0.1%"
        } else {
            "Show 0.001%"
        };
        if button(ui, place, caption, Some(MINT)) && !repeating(ui) {
            if self.result.is_some() {
                self.selected = !self.selected;
            } else {
                self.start(ui.ctx(), grade);
            }
            ui.ctx().request_discard("Change comparison accuracy");
        }
        false
    }
}
