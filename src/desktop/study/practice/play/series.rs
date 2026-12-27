//! One fresh solve per attempt. The recap keeps only the cards shown and the feedback.
mod review;
use super::*;
use chop_solver::cards::card_name;

const COUNT: usize = 5;

pub(super) struct Run {
    rows: Vec<Row>,
    step: Step,
}

enum Step {
    Working {
        job: thread::JoinHandle<Result<Question, Row>>,
        stopping: bool,
    },
    Asking(Question),
    Feedback,
    Recap,
}

struct Question {
    hand: Game,
    solved: Arc<Solved>,
    index: usize,
}

struct Row {
    board: Vec<Card>,
    cards: Option<[Card; 2]>,
    choice: Option<String>,
    result: Result<Answer, &'static str>,
}

struct Answer {
    grade: Evaluation,
    values: Vec<(String, f32)>,
}

impl Row {
    fn skipped(board: Vec<Card>, reason: &'static str) -> Self {
        Self {
            board,
            cards: None,
            choice: None,
            result: Err(reason),
        }
    }
}

impl Question {
    fn draw(source: &Solved, index: usize) -> Result<Self, Row> {
        let board_seed = seed();
        let unavailable = |reason| {
            // A failed solve returns no board. Reconstruct only that same draw for the recap.
            Row::skipped(
                fresh::draw(source.tree().spot(), board_seed).unwrap_or_default(),
                reason,
            )
        };
        let (solved, index) = fresh::solve(source, index, board_seed).map_err(unavailable)?;
        let solved = Arc::new(solved);
        let hand = Game::new(solved.clone(), index, seed()).map_err(unavailable)?;
        Ok(Self {
            hand,
            solved,
            index,
        })
    }

    fn finish(&mut self, selection: Option<usize>) -> Row {
        // Calling an all-in can expose a showdown. Keep only the original public cards.
        let v = self.hand.view();
        let mut row = Row::skipped(v.board.to_vec(), "Stopped before answering.");
        row.cards = Some(v.cards);
        let Some(i) = selection else { return row };
        let key = v.choices[i].key.clone();
        let labels: Vec<_> = v
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| move_label(&priced(c.action, v.price), i).0)
            .collect();
        row.choice = Some(labels[i].clone());
        let name = v.cards.map(card_name).concat();
        row.result = self.hand.choose(&key).and_then(|grade| {
            if let Phase::Stopped(reason) = self.hand.view().phase {
                return Err(reason);
            }
            let ev = self.solved.solution().nodes[self.index]
                .combos
                .iter()
                .find(|c| c.cards == name)
                .ok_or("No values for this hand.")?;
            let values = labels
                .into_iter()
                .zip(&ev.ev)
                .map(|(label, v)| Ok((label, v.ok_or("Missing action value.")?)))
                .collect::<Result<_, &str>>()?;
            Ok(Answer { grade, values })
        });
        row
    }
}

impl Run {
    pub(super) fn start(study: &Study, index: usize) -> Self {
        let mut run = Self {
            rows: Vec::with_capacity(COUNT),
            step: Step::Feedback,
        };
        run.next(study, index);
        run
    }

    fn next(&mut self, study: &Study, index: usize) {
        let source = study.solved.clone();
        match thread::Builder::new().spawn(move || Question::draw(&source, index)) {
            Ok(worker) => {
                self.step = Step::Working {
                    job: worker,
                    stopping: false,
                }
            }
            Err(_) => self
                .rows
                .push(Row::skipped(vec![], "Could not start the local solve.")),
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, study: &Study, index: usize) -> bool {
        let key = shortcut(ui);
        if matches!(self.step, Step::Recap) {
            return review::recap(ui, r, &self.rows, key);
        }
        let number = self.rows.len() + usize::from(!matches!(self.step, Step::Feedback));
        let top = r.min + vec2(0., 18.);
        heading(ui, top, format!("Board {number} of {COUNT}"), 23., TEXT);
        label(
            ui,
            top + vec2(164., 0.),
            "Five boards   ·   Outside session totals and History",
            14.,
            MUTED,
        );
        let stop = key == Some(Key::Escape)
            || (!matches!(self.step, Step::Working { stopping: true, .. })
                && self.rows.len() < COUNT
                && button(
                    ui,
                    rect(r.right() - 132., r.top(), 132., 36.),
                    "Stop drill",
                    None,
                )
                && !repeating(ui));
        match &mut self.step {
            Step::Working { job, stopping } => {
                *stopping |= stop;
                let message = if *stopping {
                    "Stopping after this solve · No grade"
                } else {
                    "Solving your board…"
                };
                ui.put(
                    Rect::from_center_size(r.center() - vec2(0., 54.), Vec2::splat(36.)),
                    Spinner::new().color(MINT),
                );
                centered(ui, r.center(), message, 22., TEXT);
                centered(
                    ui,
                    r.center() + vec2(0., 35.),
                    "This solve uses your Study limits and must finish before you leave.",
                    15.,
                    MUTED,
                );
                if !job.is_finished() {
                    ui.ctx().request_repaint_after(Duration::from_millis(40));
                    return false;
                }
                let Step::Working {
                    job,
                    stopping: stop,
                } = std::mem::replace(&mut self.step, Step::Feedback)
                else {
                    unreachable!()
                };
                match job.join() {
                    Ok(Ok(q)) if stop => self.rows.push(Row::skipped(
                        q.hand.view().board.to_vec(),
                        "Stopped during the solve.",
                    )),
                    Ok(Ok(q)) => self.step = Step::Asking(q),
                    Ok(Err(row)) => self.rows.push(row),
                    Err(_) => self
                        .rows
                        .push(Row::skipped(vec![], "The local solve could not finish.")),
                }
                if stop {
                    self.step = Step::Recap;
                }
            }
            Step::Asking(q) => {
                let v = q.hand.view();
                let controls = table(ui, r, &v, study.decisions[index].path.len());
                let selection = if stop {
                    None
                } else {
                    let Some(i) = question(ui, controls, &v, key) else {
                        return false;
                    };
                    Some(i)
                };
                self.rows.push(q.finish(selection));
                self.step = if stop { Step::Recap } else { Step::Feedback };
            }
            Step::Feedback => {
                let last = number == COUNT;
                if stop {
                    self.step = Step::Recap;
                } else if review::feedback(ui, r, &self.rows[number - 1], last) {
                    if last {
                        self.step = Step::Recap;
                    } else {
                        self.next(study, index);
                    }
                } else {
                    return false;
                }
            }
            Step::Recap => unreachable!(),
        }
        ui.ctx().request_repaint();
        false
    }
}
