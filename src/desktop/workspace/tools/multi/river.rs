use super::*;
use wsolver::{table::Action, three::physical::StreetReport};

pub(super) const CHECKS: [(usize, Action); 3] =
    [(0, Action::Check), (1, Action::Check), (2, Action::Check)];
pub(super) const BET: Action = Action::RaiseTo(900);

pub(super) struct Lesson {
    walk: Option<Box<walk::Walk>>,
    study: Study,
    board: Vec<u8>,
    guess: Option<usize>,
    job: Option<Job<Answer>>,
    answer: Option<Answer>,
    error: Option<String>,
}

impl Default for Lesson {
    fn default() -> Self {
        let study = example(1);
        let board = parse_board(&study.board).unwrap();
        Self {
            walk: None,
            study,
            board,
            guess: None,
            job: None,
            answer: None,
            error: None,
        }
    }
}

const CHOICES: [&str; 3] = ["More clubs", "About the same", "Fewer clubs"];

struct Answer {
    after: Arc<StreetReport>,
    solution: Arc<Solution>,
    prior: f64,
    checks: f64,
    bet: f64,
    on_clubs: f64,
    overall: f64,
    reach: f64,
}

fn run(ui: &Ui, study: Study) -> Result<Job<Answer>, String> {
    Job::start(ui.ctx().clone(), move |cancel, progress| {
        let plan = study.prepare_auto(cancel)?;
        let result = plan.layout.solve_auto(plan.options, cancel, progress)?;
        let game = result.profile.game();
        let first = game.tree().replay(&CHECKS)?;
        let faced = first.play(0, BET)?;
        let k = first
            .choices()
            .position(|(_, n)| n.index() == faced.index())
            .ok_or("Missing river bet")?;
        let report = |id| {
            result.profile.next_actions(
                id,
                game.cards().start(),
                result.workers,
                study.memory_mib,
                cancel,
            )
        };
        let before = report(first.index())?;
        let after = report(faced.index())?;
        let clubs = |c| c % 4 == 0;
        let group = before.group(clubs).ok_or("No legal clubs")?;
        let missing = "This line was never played. Try solving again.";
        let checks = group.probability.ok_or(missing)?;
        let bet = after
            .group(clubs)
            .and_then(|s| s.probability)
            .ok_or(missing)?;
        let on_clubs = group.rates.ok_or(missing)?[k];
        let overall = before.rates.ok_or(missing)?[k];
        let reach = after.reach.ok_or(missing)?;
        Ok(Answer {
            solution: Arc::new(result),
            after: Arc::new(after),
            prior: group.prior_probability,
            checks,
            bet,
            on_clubs,
            overall,
            reach,
        })
    })
}

fn story(ui: &Ui, r: Rect, board: &[u8]) {
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 14.), "River lesson", 23., TEXT);
    right(ui, pos2(r.right(), y + 14.), "Turn example", 15., BLUE);
    let field = rect(x, y + 49., r.width(), (r.height() * 0.28).clamp(128., 190.));
    ui.painter().rect_filled(field, 14, rgb(19, 63, 61));
    outline(ui, field, 14, rgb(44, 103, 96));
    ui.painter().text(
        field.center_top() + vec2(0., 23.),
        Align2::CENTER_CENTER,
        "Pot   12 bb",
        bold(17.),
        TEXT,
    );
    let w = ((field.width() - 56.) / 5.).min((field.height() - 58.) * 0.73);
    for i in 0..5 {
        let slot = Rect::from_center_size(
            field.center() + vec2((i as f32 - 2.) * (w + 7.), 15.),
            vec2(w, w / 0.73),
        );
        if let Some(c) = board.get(i) {
            card(ui, slot, *c);
        } else {
            ui.painter().rect_filled(slot, 6, rgb(26, 80, 75));
            outline(ui, slot, 6, rgb(94, 160, 145));
            ui.painter()
                .text(slot.center(), Align2::CENTER_CENTER, "?", bold(26.), MINT);
        }
    }
    readout(ui, r.with_max_y(field.bottom()), "story", || {
        format!(
            "River lesson. Turn example. Pot 12 big blinds. {}. River hidden.",
            card_names(board)
        )
    });
    let h = ((r.bottom() - field.bottom() - 82.) / 3.).min(109.);
    for (i, (title, note)) in [
        ("All three players check", "Nobody bets on the turn."),
        ("The river is dealt", "The players see it. You don’t."),
        ("Seat 1 bets 9 bb", "Three quarters of the pot."),
    ]
    .into_iter()
    .enumerate()
    {
        let row = rect(x, field.bottom() + 13. + i as f32 * h, r.width(), h);
        let p = row.left_center() + vec2(14., 0.);
        ui.painter().circle_filled(p, 14., WELL);
        ui.painter()
            .text(p, Align2::CENTER_CENTER, i + 1, bold(15.), MINT);
        heading(ui, p + vec2(29., -11.), title, 16., TEXT);
        label(ui, p + vec2(29., 11.), note, 14., MUTED);
        readout(ui, row, ("story", i), || {
            format!("{}. {title}. {note}", i + 1)
        });
    }
}

fn note(ui: &Ui, row: Rect, key: &str, text: &str, col: Color32) {
    paragraph(ui, row, text, col);
    readout(ui, row, key, || text.into());
}

impl Lesson {
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        if let Some(view) = &mut self.walk {
            if let Some(walk::Finish::Summary) = view.show(ui, body, gap, walk::Origin::River) {
                self.walk = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Explore suits")));
                ui.ctx().request_discard("Return to the river answer");
            }
            return false;
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.375).clamp(340., 428.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let left = left.shrink(20.);
        story(ui, left, &self.board);
        let r = right.shrink(24.);
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(answer) => {
                    self.answer = Some(answer);
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Try again")));
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let (Some(answer), Some(guess)) = (&self.answer, self.guess) {
            answer.explain(ui, r, guess);
            if button(
                ui,
                rect(r.right() - 177., r.bottom() - 42., 177., 42.),
                "Explore suits",
                Some(MINT),
            ) {
                self.walk = Some(Box::new(walk::Walk::river_lesson(
                    ui,
                    &answer.solution,
                    self.study.memory_mib,
                    answer.after.clone(),
                )));
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to grid")));
                ui.ctx().request_discard("Compare suits after the bet");
                return false;
            }
            if button(
                ui,
                rect(r.left(), r.bottom() - 42., 153., 42.),
                "Try again",
                None,
            ) {
                *self = Self::default();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(CHOICES[0])));
                ui.ctx().request_discard("Hide the answer");
            }
        } else {
            self.ask(ui, r);
        }
        button(
            ui,
            left.with_min_y(left.bottom() - 42.),
            "Back to setup",
            None,
        )
    }

    fn ask(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        let row = |dy, h| rect(x, y + dy, r.width(), h);
        let question = "What does the bet tell you?";
        heading(ui, pos2(x, y + 18.), question, 25., TEXT);
        readout(ui, row(0., 36.), "question", || question.into());
        note(
            ui,
            row(53., 66.),
            "ask",
            "Imagine replaying the turn many times. Among the rivers where Seat 1 bets 9 bb, would you expect more clubs, about the same, or fewer clubs than after the three checks alone?",
            TEXT,
        );
        let h = (r.height() * 0.28).clamp(128., 196.);
        let w = (r.width() - 20.) / 3.;
        for (i, name) in CHOICES.into_iter().enumerate() {
            let b = rect(x + (w + 10.) * i as f32, y + h, w, 52.);
            let selected = self.guess == Some(i);
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                let pick = button_response(ui, b, name, selected.then_some(BLUE));
                pick.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, pick.enabled(), selected, name)
                });
                if pick.clicked() {
                    self.guess = Some(i);
                    ui.ctx().request_discard("Pick an answer");
                }
            });
        }
        note(
            ui,
            row(h + 70., 50.),
            "same",
            "About the same means a change of less than one percentage point, like going from 20% to 20.5%.",
            MUTED,
        );
        let area = row(h + 146., 88.);
        if let Some(job) = &self.job {
            let msg = job
                .progress()
                .map_or("Preparing the turn example…".into(), |m| {
                    format!("Solving on this Mac   ·   Round {}", m.round)
                });
            note(ui, area, "progress", &msg, MINT);
        } else if let Some(error) = &self.error {
            note(ui, area, "error", error, CORAL);
        } else {
            note(
                ui,
                area,
                "lesson rules",
                "This uses the built-in turn example, with three possible hands per player. A big blind (bb) is the unit for bets. Your setup stays as you left it.",
                MUTED,
            );
        }
        if self.job.is_none() {
            if self.guess.is_some() {
                if button(
                    ui,
                    r.with_min_y(r.bottom() - 45.),
                    "Test my guess",
                    Some(MINT),
                ) {
                    self.error = None;
                    match run(ui, self.study.clone()) {
                        Ok(job) => self.job = Some(job),
                        Err(e) => self.error = Some(e),
                    }
                    ui.ctx().request_discard("Solve the lesson");
                }
            } else {
                note(
                    ui,
                    r.with_min_y(r.bottom() - 36.),
                    "prompt",
                    "Pick an answer to run the local solver.",
                    MINT,
                );
            }
        }
    }
}

impl Answer {
    fn explain(&self, ui: &Ui, r: Rect, guess: usize) {
        let x = r.left();
        let y = r.top();
        let row = |dy, h| rect(x, y + dy, r.width(), h);
        let diff = (self.bet - self.checks) * 100.;
        let actual = if diff.abs() < 1. {
            1
        } else if diff > 0. {
            0
        } else {
            2
        };
        let title = if actual == guess {
            format!("You got it   ·   {}", CHOICES[actual])
        } else {
            format!("{}   ·   You chose “{}”", CHOICES[actual], CHOICES[guess])
        };
        heading(ui, pos2(x, y + 16.), &title, 23., TEXT);
        readout(ui, row(0., 36.), "result", || title.clone());
        note(
            ui,
            row(48., 44.),
            "change",
            &format!(
                "Clubs start at {:.3}% before any bets. The 9 bb bet changes your estimate by {diff:+.3} percentage points from the checks alone.",
                self.prior * 100.
            ),
            TEXT,
        );
        let h = (r.height() * 0.13).clamp(58., 93.);
        for (i, (name, p, color)) in [
            ("After three checks", self.checks, BLUE),
            ("After the 9 bb bet", self.bet, MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let slot = row(95. + i as f32 * h, h);
            let pct = format!("{:.3}%", p * 100.);
            heading(ui, slot.left_top() + vec2(0., 12.), name, 16., TEXT);
            right(ui, slot.right_top() + vec2(0., 12.), &pct, 17., color);
            let bar = rect(x, slot.top() + 34., r.width(), 10.);
            ui.painter().rect_filled(bar, 5, WELL);
            ui.painter()
                .rect_filled(bar.with_max_x(x + bar.width() * p as f32), 5, color);
            readout(ui, slot, ("odds", i), || format!("{name}, {pct} clubs"));
        }
        let dy = 102. + 2. * h;
        let why = format!(
            "After three checks, Seat 1 bets 9 bb on {:.3}% of club rivers and {:.3}% of all rivers. The bet gives you a clue about the hidden card.",
            100. * self.on_clubs,
            100. * self.overall
        );
        note(ui, row(dy, 65.), "why", &why, TEXT);
        note(
            ui,
            row(dy + 67., 61.),
            "caution",
            &format!(
                "This whole sequence occurs on {:.4}% of deals in this example. Small changes in play can shift the result.",
                self.reach * 100.
            ),
            GOLD,
        );
        let stop = match self.solution.stop {
            Stop::Target => "Target met",
            Stop::Time => "Time limit",
            Stop::Rounds => "Round limit",
        };
        let kept = self.solution.kept;
        note(
            ui,
            row(dy + 134., 55.),
            "status",
            &format!(
                "PDCFR+   ·   {stop}   ·   Kept round {}   ·   Largest gain {:.3}% of the pot",
                kept.round, kept.worst_pct
            ),
            MUTED,
        );
    }
}
