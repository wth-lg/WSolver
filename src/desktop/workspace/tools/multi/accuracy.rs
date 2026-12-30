//! A full-range river where agreement depends on what you measure.
mod tighter;
use super::*;
use chop_solver::cards::{Card, parse_card};
use std::sync::atomic::AtomicBool;
use wsolver::table::Action;

const PICKS: [&str; 3] = ["Under 5 points", "5 to 20 points", "Over 20 points"];
const GOAL: f64 = 0.5;

fn queens() -> [Card; 2] {
    ["Qs", "Qh"].map(|name| parse_card(name).unwrap())
}

struct Run {
    name: &'static str,
    round: u32,
    gain: f64,
    pass: bool,
    bet: f64,
}

struct Answer {
    runs: [Run; 2],
    overall: f64,
    per_hand: f64,
    weight: f64,
}

fn setup(goal: f64) -> Study {
    let mut s = example(3);
    s.rounds = 5000;
    s.target_pct = goal;
    s
}

fn solve(goal: f64, stop: &AtomicBool) -> Result<Answer, String> {
    let s = setup(goal);
    let board = parse_board(&s.board).expect("river board");
    let c = s.compare_at(0, &board, "pcfr-plus", stop, |_| {})?;
    let d = &c.trials()[0].analysis;
    let hand = d
        .decision
        .hands
        .iter()
        .position(|h| queens().iter().all(|v| h.cards.contains(v)))
        .ok_or("Missing pocket queens")?;
    let bet = d
        .actions
        .iter()
        .position(|a| *a == Action::RaiseTo(300))
        .ok_or("Missing 3 bb bet")?;
    c.hand_change(hand)
        .ok_or("Both methods need to play this hand")?;
    let runs = c.trials().each_ref().map(|t| Run {
        name: t.name,
        round: t.kept.round,
        gain: t.kept.worst_pct,
        pass: t.stop == Stop::Target,
        bet: t.analysis.decision.hands[hand].policy[bet] * 100.,
    });
    let changes = c.changes().ok_or("Cannot compare the two ranges")?;
    Ok(Answer {
        runs,
        overall: changes.distance * 100.,
        per_hand: changes.shared.ok_or("No shared hands")?.distance * 100.,
        weight: d.decision.hands[hand].share.unwrap() * 100.,
    })
}

#[derive(Default)]
pub(super) struct Lesson {
    ready: bool,
    pick: Option<usize>,
    job: Option<Job<Answer>>,
    answer: Option<Answer>,
    tighter: tighter::Page,
    error: Option<String>,
}

fn focus(ui: &Ui, title: &str) {
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
    ui.ctx().request_discard("Show the next accuracy step");
}

pub(super) enum View {
    Stay,
    Close,
    Edit(Box<Study>),
}

impl Lesson {
    pub(super) fn show(&mut self, ui: &Ui, body: Rect, gap: f32) -> View {
        if !self.ready {
            self.ready = true;
            focus(ui, PICKS[0]);
        }
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(v) => {
                    if let Some(i) = self.tighter.active {
                        self.tighter.saved[i] = Some(v);
                        focus(ui, "First result");
                    } else {
                        self.answer = Some(v);
                        focus(ui, "Tighten goal");
                    }
                }
                Err(e) => {
                    self.error = Some(e);
                    focus(
                        ui,
                        if self.tighter.active.is_some() {
                            "Solve this goal"
                        } else {
                            "Check my pick"
                        },
                    );
                }
            }
        }
        let split = body.left() + (body.width() * 0.41).min(510.);
        let l = body.with_max_x(split);
        let r = body.with_min_x(split + gap);
        panel(ui, l);
        panel(ui, r);
        let (l, r) = (l.shrink(20.), r.shrink(21.));
        let goal = self.tighter.goal();
        board(ui, l, goal);
        let esc = ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|v| v.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(j) = &self.job {
            let msg = "Solving both strategies on this Mac…";
            heading(ui, r.min + vec2(0., 32.), msg, 20., TEXT);
            readout(ui, r.with_max_y(r.top() + 60.), "lesson progress", || {
                msg.into()
            });
            if button(ui, r.with_min_y(r.bottom() - 44.), "Stop solves", None) || esc {
                j.stop();
            }
            return View::Stay;
        }
        let measured = self.tighter.active.map_or_else(
            || self.answer.is_some(),
            |i| self.tighter.saved[i].is_some(),
        );
        if measured
            && button(
                ui,
                rect(r.right() - 146., r.top(), 146., 37.),
                "Edit this study",
                None,
            )
        {
            return View::Edit(Box::new(setup(goal)));
        }
        if self.tighter.active.is_some() {
            if button(
                ui,
                rect(l.right() - 112., l.top(), 112., 38.),
                "First result",
                None,
            ) || esc
            {
                self.tighter.active = None;
                self.error = None;
                focus(ui, "Tighten goal");
            } else if self
                .tighter
                .show(ui, r, self.answer.as_ref().unwrap(), &mut self.error)
            {
                self.start(ui, goal);
            }
            return View::Stay;
        }
        if button(ui, rect(l.right() - 90., l.top(), 90., 38.), "Back", None) || esc {
            return View::Close;
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let bottom = r.with_min_y(r.bottom() - 43.);
        if let Some(answer) = &self.answer {
            answer.reveal(ui, r, self.pick.unwrap());
            if button(ui, bottom.with_min_x(x + 150.), "Tighten goal", Some(MINT)) {
                self.tighter.active = Some(2);
                focus(
                    ui,
                    if self.tighter.saved[2].is_some() {
                        "First result"
                    } else {
                        "Solve this goal"
                    },
                );
            }
            if button(ui, bottom.with_max_x(x + 140.), "Try again", None) {
                *self = Self::default();
                focus(ui, PICKS[0]);
            }
            return View::Stay;
        }
        let title = "Will they play alike?";
        let question = "You act first with pocket queens. Two methods aim for the same accuracy. How far apart will their chances of betting 3 bb be with this hand?";
        let example = "If one bets 60% of the time and the other bets 45%, the difference is 15 percentage points.";
        heading(ui, pos2(x, y + 17.), title, 25., TEXT);
        paragraph(ui, rect(x, y + 50., w, 61.), question, TEXT);
        paragraph(ui, rect(x, y + 121., w, 44.), example, MUTED);
        readout(ui, r.with_max_y(y + 163.), "predict a gap", || {
            format!("{title} {question} {example}")
        });
        let h = ((r.height() - 301.) / 3.).min(79.);
        for (i, &name) in PICKS.iter().enumerate() {
            let b = rect(x, y + 171. + i as f32 * h, w, h - 10.);
            let active = self.pick == Some(i);
            let pick = button_response(ui, b, name, active.then_some(MINT));
            pick.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, name));
            ui.ctx()
                .accesskit_node_builder(pick.id, |n| n.set_selected(active));
            if pick.clicked() {
                self.pick = Some(i);
                self.error = None;
                ui.ctx().request_discard("Select the prediction");
            }
        }
        let help = match &self.error {
            Some(e) => e.as_str(),
            None if self.pick.is_none() => {
                "Pick a distance. You’ll see the actual play after two local solves."
            }
            None => "Both methods get up to 5,000 rounds. Your study stays as you left it.",
        };
        let hint = r
            .with_min_y(r.bottom() - 118.)
            .with_max_y(bottom.top() - 8.);
        paragraph(
            ui,
            hint,
            help,
            if self.error.is_some() { GOLD } else { MUTED },
        );
        readout(ui, hint, "prediction help", || help.into());
        if self.pick.is_some() && button(ui, bottom, "Check my pick", Some(MINT)) {
            self.start(ui, GOAL);
        }
        View::Stay
    }

    fn start(&mut self, ui: &Ui, goal: f64) {
        self.error = None;
        match Job::start(ui.ctx().clone(), move |stop, _| solve(goal, stop)) {
            Ok(j) => {
                self.job = Some(j);
                focus(ui, "Stop solves");
            }
            Err(e) => self.error = Some(e),
        }
    }
}

fn board(ui: &Ui, l: Rect, pct: f64) {
    let (x, y, w) = (l.left(), l.top(), l.width());
    let title = "Accuracy lesson";
    heading(ui, pos2(x, y + 18.), title, 22., TEXT);
    let felt = rect(x, y + 58., w, (l.height() - 273.).min(294.));
    ui.painter().rect_filled(felt, 14, rgb(19, 63, 61));
    static BOARD: std::sync::LazyLock<Vec<Card>> =
        std::sync::LazyLock::new(|| parse_board(&example(3).board).unwrap());
    let name = "River   ·   11 bb pot";
    let hero = "Seat 1   ·   You act first";
    let size = ((w - 64.) / 5.).min((felt.height() - 96.) / 2.85);
    for (k, (label, cards)) in [(name, BOARD.as_slice()), (hero, &queens()[..])]
        .into_iter()
        .enumerate()
    {
        let top = felt.top() + k as f32 * felt.height() / 2.;
        ui.painter().text(
            pos2(felt.center().x, top + 20.),
            Align2::CENTER_CENTER,
            label,
            bold(16.),
            TEXT,
        );
        for (j, &v) in cards.iter().enumerate() {
            let a = (j as f32 - (cards.len() - 1) as f32 * 0.5) * (size + 7.);
            card(
                ui,
                rect(
                    felt.center().x + a - size * 0.5,
                    top + 38.,
                    size,
                    size * 1.39,
                ),
                v,
            );
        }
    }
    let stakes = "Stacks of 17, 9 and 23 bb. Every player starts with all possible hands.";
    let goal = format!("Goal   ·   {pct}% of the pot");
    let cap = crate::desktop::deal::bb(pct * 11. / 100.);
    let cap = cap.trim_end_matches('0');
    let note = format!(
        "Keep two players’ strategies fixed. Can the third gain more than {cap} bb per deal on average by changing their play? To pass, the answer must be no for all three seats."
    );
    let y = felt.bottom();
    paragraph(ui, rect(x, y + 15., w, 55.), stakes, MUTED);
    heading(ui, pos2(x, y + 92.), &goal, 18., MINT);
    paragraph(ui, rect(x, y + 117., w, 97.), &note, TEXT);
    readout(ui, l.with_min_y(felt.top()), "accuracy board", || {
        format!(
            "{title}. {name}. {}. {hero}. {}. {stakes} {goal}. {note}",
            card_names(&BOARD),
            card_names(&queens())
        )
    });
}

impl Answer {
    fn reveal(&self, ui: &Ui, r: Rect, pick: usize) {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let distance = (self.runs[0].bet - self.runs[1].bet).abs();
        let actual = if distance < 5. {
            0
        } else if distance <= 20. {
            1
        } else {
            2
        };
        let verdict = if !self.runs.iter().all(|v| v.pass) {
            "Goal missed. Keep this result provisional."
        } else if actual == pick {
            "Good read. Both methods met the goal."
        } else {
            "Both met the goal. The bet frequencies differ."
        };
        let title = format!("{distance:.2} points apart");
        heading(ui, pos2(x, y + 17.), &title, 25., TEXT);
        let note = format!("{verdict} You chose “{}”.", PICKS[pick]);
        paragraph(ui, rect(x, y + 48., w, 49.), &note, MUTED);
        let action = "Bet 3 bb with pocket queens";
        heading(ui, pos2(x, y + 115.), action, 18., TEXT);
        readout(
            ui,
            r.with_min_y(y + 44.).with_max_y(y + 134.),
            "prediction answer",
            || format!("{title}. {note} {action}"),
        );
        let step = ((r.height() - 339.) / 2.).min(115.);
        for (i, v) in self.runs.iter().enumerate() {
            let color = [MINT, BLUE][i];
            let band = rect(x, y + 140. + i as f32 * step, w, step - 9.);
            ui.painter().rect_filled(band, 8, WELL);
            let inner = band.shrink(12.);
            let value = format!("{:.3}%", v.bet);
            heading(ui, inner.min + vec2(0., 9.), v.name, 16., color);
            let info = format!("Round {}   ·   Gain {:.3}%", v.round, v.gain);
            label(
                ui,
                pos2(x + w * 0.24, inner.top() + 9.),
                &info,
                14.,
                if v.pass { MUTED } else { GOLD },
            );
            right(ui, inner.right_top() + vec2(0., 9.), &value, 17., color);
            let bar = inner.with_min_y(inner.bottom() - 9.);
            ui.painter().rect_filled(bar, 4, LINE);
            if v.bet > 0. {
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + bar.width() * v.bet as f32 / 100.),
                    4,
                    color,
                );
            }
            readout(ui, band, ("lesson bet", i), || {
                format!("{} bets {value}. {info}", v.name)
            });
        }
        let top = y + 144. + 2. * step;
        let takeaway = "One hand is a small part of the range";
        let why = format!(
            "These two queens make up just {:.3}% of hands. Across the entire range, only {:.3}% of play shifts between actions. A goal across all deals can leave room for different choices on one hand.",
            self.weight, self.overall
        );
        heading(ui, pos2(x, top + 13.), takeaway, 18., TEXT);
        paragraph(ui, rect(x, top + 38., w, 88.), &why, MUTED);
        readout(ui, rect(x, top, w, 126.), "answer why", || {
            format!("{takeaway}. {why}")
        });
    }
}
