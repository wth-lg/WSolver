//! Solve each board once. Keep only the visible decision and its action values for retries.
mod review;
use super::*;
use chop_solver::cards::card_name;
use wsolver::{navigation::Choice, play::Played};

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
    Retry {
        row: usize,
        picked: Option<usize>,
    },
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
    result: Result<Box<Answer>, &'static str>,
}

struct Answer {
    grade: Evaluation,
    picked: usize,
    values: Vec<Value>,
    hero: usize,
    history: Vec<Played>,
    pot: f32,
    behind: [f32; 2],
    price: f32,
    choices: Vec<Choice>,
}

struct Value {
    ev: f32,
    frequency: f32,
}

impl Answer {
    fn label(&self, i: usize) -> String {
        move_label(&priced(self.choices[i].action, self.price), i).0
    }

    fn loss(&self, i: usize) -> f32 {
        // Match Hand::choose before formatting or applying the Close threshold.
        self.grade.best_ev - self.values[i].ev
    }

    fn view<'a>(&'a self, row: &'a Row) -> View<'a> {
        View {
            phase: Phase::Hero,
            hero: self.hero,
            board: &row.board,
            cards: row.cards.expect("Graded board has a hand"),
            history: &self.history,
            pot: self.pot,
            behind: self.behind,
            price: self.price,
            choices: &self.choices,
        }
    }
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
        let View {
            hero,
            history,
            pot,
            behind,
            price,
            choices,
            ..
        } = v;
        row.choice = Some(move_label(&priced(choices[i].action, price), i).0);
        let name = v.cards.map(card_name).concat();
        let history = history
            .iter()
            .map(|a| Played {
                key: a.key.clone(),
                ..*a
            })
            .collect();
        let choices: Vec<_> = choices
            .iter()
            .map(|c| Choice {
                key: c.key.clone(),
                ..*c
            })
            .collect();
        row.result = self.hand.choose(&choices[i].key).and_then(|grade| {
            if let Phase::Stopped(reason) = self.hand.view().phase {
                return Err(reason);
            }
            let hand = self.solved.solution().nodes[self.index]
                .combos
                .iter()
                .find(|c| c.cards == name)
                .ok_or("No values for this hand.")?;
            let values = choices
                .iter()
                .map(|c| {
                    Ok(Value {
                        ev: hand.ev[c.column].ok_or("Missing action value.")?,
                        frequency: hand.strategy[c.column],
                    })
                })
                .collect::<Result<_, &str>>()?;
            Ok(Box::new(Answer {
                grade,
                picked: i,
                values,
                hero,
                history,
                pot,
                behind,
                price,
                choices,
            }))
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
            return review::recap(ui, r, &self.rows, key, &mut self.step);
        }
        if let Step::Retry { row, picked } = &mut self.step {
            if review::retry(ui, r, &self.rows[*row], *row + 1, picked, key) {
                self.step = Step::Recap;
                ui.ctx().request_repaint();
            }
            return false;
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
            Step::Recap | Step::Retry { .. } => unreachable!(),
        }
        ui.ctx().request_repaint();
        false
    }
}
