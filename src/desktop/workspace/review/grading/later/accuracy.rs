//! Publish a target change only once both methods have a report.
use super::*;

type Batch = Result<Vec<(usize, Report)>, String>;

enum Update {
    Row {
        index: usize,
        answer: Answer,
        next: usize,
    },
    Done(Batch),
}

pub(super) struct Job {
    cancel: Arc<AtomicBool>,
    goal: Goal,
    methods: String,
    rx: Receiver<Update>,
}

impl Job {
    pub(super) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub(super) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

impl Comparison {
    pub(super) fn solve(&mut self, ctx: &Context, grade: &Analysis, goal: Goal, indices: &[usize]) {
        let pending: Vec<_> = indices
            .iter()
            .copied()
            .filter(|&i| !matches!(self.slots[i].answer(goal), Some(Ok(_))))
            .map(|i| (i, self.slots[i].method))
            .collect();
        ctx.request_discard("Switch hand prices");
        if pending.is_empty() {
            self.goal = goal;
            return;
        }
        let stream = self.survey.is_some();
        if stream {
            self.active = pending[0].0;
            self.slots[self.active].answers[goal as usize] = None;
        }
        let methods = pending
            .iter()
            .map(|(_, method)| method.title)
            .collect::<Vec<_>>()
            .join(" and ");
        let input = Input::from_grade(grade);
        let input = match goal {
            Goal::Original => input,
            Goal::Tight => input.and_then(Input::tighter),
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        self.job = Some(Job {
            cancel: cancel.clone(),
            goal,
            methods,
            rx,
        });
        let ctx = ctx.clone();
        thread::spawn(move || {
            let answer = input.and_then(|input| {
                let mut reports = Vec::with_capacity(pending.len());
                let mut pending = pending.into_iter().peekable();
                while let Some((index, method)) = pending.next() {
                    if cancel.load(Ordering::Relaxed) {
                        return Err("Check cancelled.".into());
                    }
                    let answer = input.run(method.trial, &cancel).map_err(|error| {
                        format!("{} — {}", method.title, view::explanation(&error))
                    });
                    if stream && let Some(&(next, _)) = pending.peek() {
                        if tx
                            .send(Update::Row {
                                index,
                                answer,
                                next,
                            })
                            .is_err()
                        {
                            return Err("Check closed.".into());
                        }
                        ctx.request_repaint();
                    } else {
                        reports.push((index, answer?));
                    }
                }
                Ok(reports)
            });
            let _ = tx.send(Update::Done(answer));
            ctx.request_repaint();
        });
    }

    // Keep the solve slot until a cancelled worker has dropped its trainer.
    pub fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let answer = loop {
            match job.rx.try_recv() {
                Ok(Update::Row {
                    index,
                    answer,
                    next,
                }) => {
                    if !job.cancelled() {
                        self.slots[index].answers[job.goal as usize] = Some(answer);
                        self.active = next;
                        self.slots[next].answers[job.goal as usize] = None;
                    }
                }
                Ok(Update::Done(answer)) => break answer,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err("The comparison stopped. Try smaller ranges.".into());
                }
            }
        };
        if !job.cancelled() {
            match answer {
                Ok(reports) => {
                    for (i, report) in reports {
                        self.slots[i].answers[job.goal as usize] = Some(Ok(report));
                    }
                    self.goal = job.goal;
                }
                Err(error) if job.goal != self.goal => self.issue = Some(error),
                Err(error) => {
                    self.slots[self.active].answers[self.goal as usize] = Some(Err(error))
                }
            }
        }
        self.job = None;
    }

    pub(super) fn checking(&self) -> bool {
        self.issue.is_some() || self.job.as_ref().is_some_and(|job| job.goal != self.goal)
    }

    pub(super) fn check_status(&self, ui: &mut Ui, r: Rect, grade: &Analysis) -> bool {
        let area = r.shrink2(vec2(120., 134.));
        let (title, message, action) = match &self.job {
            Some(job) if job.cancelled() => (
                "Stopping the check…".into(),
                "Your earlier comparison will return in a moment.".into(),
                None,
            ),
            Some(job) => (
                format!("Checking {} at {}%", job.methods, job.goal.percent(grade)),
                format!(
                    "We run one method at a time with the same ranges and sizes. Allow up to {} rounds or {} seconds per method. Cancel to keep both earlier results.",
                    grade.spot["max_iterations"], grade.spot["max_seconds"]
                ),
                Some("Cancel check"),
            ),
            None => (
                "Couldn’t finish the check".into(),
                format!(
                    "{} Both earlier results are still available.",
                    self.issue.as_deref().unwrap_or_default()
                ),
                Some("Back to comparison"),
            ),
        };
        let p = area.min;
        heading(ui, p + vec2(0., 24.), &title, 23., TEXT);
        paragraph(ui, area.with_min_y(p.y + 64.), &message, TEXT);
        readout(ui, area, "paired check", || format!("{title}. {message}"));
        action.is_some_and(|action| {
            button(ui, rect(p.x, p.y + 205., 210., 36.), action, Some(MINT)) && !repeating(ui)
        })
    }
}
