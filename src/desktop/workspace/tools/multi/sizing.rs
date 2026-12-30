//! Two river decisions that differ only in the allowed raises.
mod forced;
use super::*;
use wsolver::three::physical::sizing::{Activity, Comparison, Menu, Outcome, Ranking};

const CHOICES: [&str; 4] = ["Bet 3 bb", "Bet 8 bb", "All-in 24 bb", "Too close to call"];
const RULES: [&str; 2] = ["No raises", "All-in raises"];

#[derive(Default)]
struct Case {
    guess: Option<usize>,
    answer: Option<(Comparison, Ranking)>,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct Lesson {
    forced: Option<Box<forced::Test>>,
    cases: [Case; 2],
    active: usize,
    job: Option<Job<(Comparison, Ranking)>>,
}

pub(super) enum View {
    Stay,
    Close,
    Edit,
}

fn setup(active: usize) -> Study {
    let mut study: Study = from_json(include_bytes!(
        "../../../../../examples/three-study-sizing.json"
    ))
    .expect("sizing lesson");
    if active == 1 {
        study.river.push_str(" / all-in");
    }
    study
}

fn river_board(ui: &Ui, felt: Rect) {
    let (w, height) = (felt.width(), felt.height());
    ui.painter().rect_filled(felt, 12, rgb(19, 63, 61));
    static BOARD: std::sync::LazyLock<Vec<chop_solver::cards::Card>> =
        std::sync::LazyLock::new(|| parse_board(&setup(0).board).expect("sizing board"));
    let pot = "River    ·    10 bb pot";
    ui.painter().text(
        felt.center_top() + vec2(0., 24.),
        Align2::CENTER_CENTER,
        pot,
        bold(17.),
        TEXT,
    );
    for (i, &v) in BOARD.iter().enumerate() {
        let size = ((w - 53.) / 5.).min((height - 57.) * 0.70);
        let p = felt.center() + vec2((i as f32 - 2.) * (size + 7.), 17.);
        card(ui, Rect::from_center_size(p, vec2(size, size * 1.39)), v);
    }
    readout(ui, felt, "sizing board", || {
        format!("Sizing lesson. {pot}. {}", card_names(&BOARD))
    });
}

impl Lesson {
    pub(super) fn study(&self) -> Study {
        setup(self.active)
    }
    fn start(&mut self, ui: &Ui) {
        let s = self.study();
        let context = ui.ctx().clone();
        match Job::start(context, move |stop, update| {
            let menu = {
                let plan = s.prepare_auto(stop)?;
                Menu::at(&plan.layout, 0, plan.layout.cards().start())?
            };
            let c = menu
                .compare_batch(&s, 1, stop, |activity| {
                    if let Activity::Serial(p) = activity
                        && let Some(m) = p.measurement
                    {
                        update(m)
                    }
                })?
                .comparison;
            let rank = c.rank(0.)?;
            Ok((c, rank))
        }) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.cases[self.active].error = Some(e),
        }
    }
    pub(super) fn show(&mut self, ui: &Ui, r: Rect, gap: f32) -> View {
        if let Some(test) = &mut self.forced {
            if test.show(ui, r, gap) {
                self.forced = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Force 3 bb")));
                ui.ctx().request_discard("Return to the size prediction");
            }
            return View::Stay;
        }
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            let case = &mut self.cases[self.active];
            match done {
                Ok(answer) => case.answer = Some(answer),
                Err(e) => case.error = Some(e),
            }
            ui.memory_mut(|m| {
                m.request_focus(ui.make_persistent_id(if case.answer.is_some() {
                    "Try again"
                } else {
                    "Check my pick"
                }))
            });
            ui.ctx().request_discard("Review a single bet");
        }
        let left = r.with_max_x(r.left() + (r.width() * 0.4).clamp(367., 503.));
        let right = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let l = left.shrink(19.);
        let r = right.shrink(21.);
        if self.board(ui, l) {
            return View::Close;
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = "Which bet would you keep?";
        heading(ui, pos2(x, y + 16.), title, 24., TEXT);
        let note = "Keep one bet size for Seat 1. Checking stays available. Which bet gives the highest average return after everyone adjusts?";
        paragraph(ui, rect(x, y + 49., w, 60.), note, MUTED);
        readout(ui, r.with_max_y(y + 108.), "question", || {
            format!("{title} {note}")
        });
        let case = &mut self.cases[self.active];
        if let Some((c, rank)) = &case.answer {
            reveal(ui, r, c, rank, case.guess.unwrap());
            if button(ui, rect(x, r.bottom() - 41., 137., 41.), "Try again", None) {
                *case = Case::default();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(CHOICES[0])));
                ui.ctx().request_discard("Guess another size");
            }
            if button(
                ui,
                rect(x + 149., r.bottom() - 41., w - 322., 41.),
                "Force 3 bb",
                None,
            ) {
                self.forced = Some(Box::new(forced::Test::begin(ui)));
                ui.ctx().request_discard("Test the same bet on every hand");
            }
            if button(
                ui,
                rect(r.right() - 161., r.bottom() - 41., 161., 41.),
                "Edit example",
                Some(BLUE),
            ) {
                return View::Edit;
            }
        } else if let Some(job) = &self.job {
            let msg = "Solving the full hand and three single-bet games on this Mac…";
            paragraph(ui, r.with_min_y(y + 164.), msg, MINT);
            readout(ui, r.with_min_y(y + 164.), "running", || msg.into());
            if button(
                ui,
                rect(x, r.bottom() - 41., 145., 41.),
                "Stop solves",
                None,
            ) {
                job.stop();
            }
        } else {
            let h = ((r.height() - 269.) / 4.).min(72.);
            for (i, name) in CHOICES.iter().enumerate() {
                let box_r = rect(x, y + 124. + i as f32 * h, w, h - 8.);
                if button(ui, box_r, name, (case.guess == Some(i)).then_some(MINT)) {
                    case.guess = Some(i);
                    case.error = None;
                    ui.ctx().request_discard("Record the size prediction");
                }
            }
            let hint=case.error.as_deref().unwrap_or(if case.guess.is_none(){"Pick a size, or choose “Too close to call” if the returns look hard to separate."}else{"Check your pick against four fresh solves. The original setup stays as you left it."});
            let help = r.with_min_y(r.bottom() - 120.).with_max_y(r.bottom() - 58.);
            paragraph(
                ui,
                help,
                hint,
                if case.error.is_some() { CORAL } else { MUTED },
            );
            readout(ui, help, "lesson note", || hint.to_owned());
            if case.guess.is_some()
                && button(
                    ui,
                    rect(r.right() - 162., r.bottom() - 41., 162., 41.),
                    "Check my pick",
                    Some(MINT),
                )
            {
                case.error = None;
                self.start(ui);
                ui.ctx().request_discard("Solve the prediction");
            }
        }
        View::Stay
    }

    fn board(&mut self, ui: &Ui, r: Rect) -> bool {
        let (x, y, w) = (r.left(), r.top(), r.width());
        heading(ui, pos2(x, y + 18.), "Sizing lesson", 23., TEXT);
        let height = (r.height() * 0.26).clamp(133., 210.);
        let felt = rect(x, y + 54., w, height);
        river_board(ui, felt);
        let stride = ((r.bottom() - felt.bottom() - 196.) / 3.).clamp(37., 76.);
        for (i, (seat, range, stack)) in [
            ("Seat 1", "Aces or nines", "24 bb"),
            ("Seat 2", "Jacks or suited 8–3", "11 bb"),
            ("Seat 3", "Tens or suited A–K", "19 bb"),
        ]
        .into_iter()
        .enumerate()
        {
            let band = rect(x, felt.bottom() + 15. + i as f32 * stride, w, stride - 5.);
            ui.painter()
                .rect_filled(band, 8, if i == 0 { rgb(24, 57, 61) } else { WELL });
            let line = band.shrink2(vec2(12., 0.));
            let col = if i == 0 { MINT } else { TEXT };
            heading(ui, line.left_center(), seat, 15., col);
            label(ui, line.left_center() + vec2(68., 0.), range, 15., col);
            right(ui, line.right_center(), stack, 15., col);
            readout(ui, line, ("range", i), || {
                format!("{seat}. {range}. {stack} behind.")
            });
        }
        let line = r.bottom() - 165.;
        if self.job.is_none() {
            for (i, name) in RULES.iter().enumerate() {
                if button(
                    ui,
                    rect(x + (w + 8.) * i as f32 / 2., line, (w - 8.) / 2., 37.),
                    name,
                    (i == self.active).then_some(BLUE),
                ) {
                    self.active = i;
                    ui.ctx().request_discard("Switch the raise rule");
                }
            }
        }
        let rule = if self.active == 0 {
            "Facing a bet, players can only fold or call."
        } else {
            "Facing a bet, players can also raise all-in. All cards, stacks and opening bets stay the same."
        };
        let desc = rect(x, line + 50., w, 65.);
        paragraph(ui, desc, rule, MUTED);
        readout(ui, desc, "raise rule", || {
            format!("{}. {rule}", RULES[self.active])
        });
        button(
            ui,
            rect(x, r.bottom() - 41., 153., 41.),
            "Back to setup",
            None,
        )
    }
}

fn reveal(ui: &Ui, r: Rect, c: &Comparison, rank: &Ranking, guess: usize) {
    let pos = |f: f32, dy| pos2(r.left() + r.width() * f, r.top() + dy);
    let (answer, hit) = match rank.outcome {
        Outcome::Ahead(i) => (format!("{} leads", CHOICES[i]), i == guess),
        Outcome::Close => ("Too close to call".into(), guess == 3),
        _ => ("Inconclusive".into(), false),
    };
    let result = if hit {
        format!("Good read   ·   {answer}")
    } else {
        format!("{answer}   ·   You picked {}", CHOICES[guess])
    };
    let area = rect(r.left(), r.top() + 101., r.width(), 36.);
    crate::desktop::deal::fit(ui, area, &result, 19., if hit { MINT } else { GOLD });
    readout(ui, area, "prediction", || result.clone());
    heading(ui, pos(0.02, 161.), "Available bets", 14., MUTED);
    right(ui, pos(0.62, 161.), "Bet frequency", 14., MUTED);
    right(ui, pos(0.976, 161.), "Return (bb)", 14., MUTED);
    let h = ((r.height() - 345.) / 4.).clamp(38., 70.);
    for (i, t) in c.rows.iter().chain([&c.reference]).enumerate() {
        let mid = 178. + (i as f32 + 0.5) * h;
        let row = rect(r.left(), r.top() + mid - 0.5 * h, r.width(), h - 5.);
        let best = rank.outcome == Outcome::Ahead(i);
        let original = i == c.rows.len();
        if !original {
            ui.painter()
                .rect_filled(row, 8, if best { rgb(24, 57, 61) } else { WELL });
        }
        let name = if original {
            "All three sizes"
        } else {
            CHOICES[i]
        };
        let freq = t.rates.as_ref().map_or_else(
            || "Unplayed".into(),
            |v| walk::frequency(v[1..].iter().sum()),
        );
        let ret = format!("{:.4}", t.kept.values[c.seat].policy / 100.);
        heading(
            ui,
            pos(0.02, mid),
            name,
            16.,
            if original {
                BLUE
            } else if best {
                MINT
            } else {
                TEXT
            },
        );
        right(ui, pos(0.62, mid), &freq, 15., TEXT);
        right(ui, pos(0.976, mid), &ret, 15., TEXT);
        readout(ui, row, ("lesson bet", i), || {
            format!("{name}. Bet frequency {freq}. Return {ret} bb.")
        });
    }
    let margin = rank.lead.unwrap_or_default() / 100.;
    let gain = rank.largest_gain / 100.;
    let message=match rank.outcome{
        Outcome::Ahead(i)=>{
            let change=(c.rows[i].kept.values[c.seat].policy-c.reference.kept.values[c.seat].policy)/100.;
            format!("The lead exceeds the gain one player could still make alone. Keeping this bet changes the full game return by {change:+.4} bb.")
        },
        Outcome::Close if c.rows.iter().all(|t| t.rates.as_ref().is_some_and(|r|r[0]>0.999))=>"The lead is within one player’s remaining gain. Seat 1 checks over 99.9% of the time with each single bet.".into(),
        Outcome::Close=>"The lead is within one player’s remaining gain. We can’t confidently separate these returns.".into(),
        _=>"A game fell short of its target or missed this decision. Leave this pick ungraded.".into(),
    };
    let summary = format!("Top two differ by {margin:.4} bb   ·   Largest gain {gain:.4} bb");
    let band = rect(r.left(), r.top() + 185. + h * 4., r.width(), 27.);
    crate::desktop::deal::fit(ui, band, &summary, 15., TEXT);
    paragraph(
        ui,
        r.with_min_y(band.bottom() + 8.)
            .with_max_y(r.bottom() - 50.),
        &message,
        MUTED,
    );
    readout(
        ui,
        r.with_min_y(band.top()).with_max_y(r.bottom() - 50.),
        "quality",
        || format!("{summary}. {message}"),
    );
}
