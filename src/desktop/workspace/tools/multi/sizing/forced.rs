//! A paired experiment. Only Seat 1's opening action is fixed.
use super::*;
use crate::desktop::model::{class, class_index};
use std::sync::atomic::AtomicBool;
use wsolver::{
    table::{Action, streets::Node},
    three::physical::{
        Decision,
        lock::{Rule, Share},
    },
};

struct ResultRow {
    value: f64,
    gain: f64,
    fold_second: f64,
    fold: f64,
    call: f64,
}

struct Raise {
    frequency: f64,
    tens: f64,
    suited_ak: f64,
    aces: f64,
    nines: f64,
}

pub(super) struct Pair {
    rows: [ResultRow; 2],
    raise: Raise,
}

fn at(node: Node<'_>, action: Action) -> Result<usize, &'static str> {
    node.choices()
        .position(|(a, _)| a == action)
        .ok_or("The example has different bets.")
}

fn rate(d: &Decision, index: usize) -> Result<f64, &'static str> {
    d.rates
        .as_ref()
        .map(|r| r[index])
        .ok_or("This line was never played.")
}

// Condition on the hands actually reaching this action. Blockers can
// change the weights even when each combo starts at the same frequency.
fn group(d: &Decision, index: usize, name: &str) -> Result<f64, &'static str> {
    let mut total = 0.;
    let mut used = 0.;
    for h in &d.hands {
        if class(class_index(h.cards)) == name {
            let weight = h.share.unwrap_or_default();
            total += weight;
            used += weight * h.policy[index];
        }
    }
    if total <= 0. {
        return Err("This hand never reached the decision.");
    }
    Ok(used / total)
}

fn solve(
    raises: bool,
    stop: &AtomicBool,
    update: &mut (dyn FnMut(Measurement) + Send),
) -> Result<(ResultRow, Option<Raise>), String> {
    let mut study = setup(usize::from(raises));
    study.locks.push(Rule {
        board: study.board.clone(),
        line: vec![],
        seat: 1,
        hands: "all".into(),
        actions: ["check", "3bb", "8bb", "24bb"]
            .into_iter()
            .map(|name| Share {
                action: name.into(),
                fixed_bp: (name == "3bb").then_some(10_000),
            })
            .collect(),
    });
    let plan = study.prepare_auto(stop)?;
    let result = plan.layout.solve_auto(plan.options, stop, update)?;
    if result.stop != Stop::Target {
        return Err(
            "A game missed its accuracy target. Return to your answer to try again.".into(),
        );
    }
    let game = result.profile.game();
    let inspect = |node: Node<'_>| {
        result
            .profile
            .inspect(node.index(), game.cards().start(), stop)
    };
    let bet = game.tree().root().play(0, Action::RaiseTo(300))?;
    let fold = bet.play(1, Action::Fold)?;
    let third = inspect(fold)?;
    let row = ResultRow {
        value: result.kept.values[0].policy / 100.,
        gain: result.kept.worst_pct,
        fold_second: rate(&inspect(bet)?, at(bet, Action::Fold)?)?,
        fold: rate(&third, at(fold, Action::Fold)?)?,
        call: rate(&third, at(fold, Action::Call)?)?,
    };
    if !raises {
        return Ok((row, None));
    }
    let shove = Action::RaiseTo(1900);
    let i = at(fold, shove)?;
    let facing = fold.play(2, shove)?;
    let j = at(facing, Action::Call)?;
    let first = inspect(facing)?;
    Ok((
        row,
        Some(Raise {
            frequency: rate(&third, i)?,
            tens: group(&third, i, "TT")?,
            suited_ak: group(&third, i, "AKs")?,
            nines: group(&first, j, "99")?,
            aces: group(&first, j, "AA")?,
        }),
    ))
}

pub(super) enum Test {
    Running(Job<Pair>),
    Done(Pair),
    Failed(String),
}

impl Test {
    pub(super) fn begin(ui: &Ui) -> Self {
        match Job::start(ui.ctx().clone(), |stop, update| {
            let (a, _) = solve(false, stop, update)?;
            let (b, raise) = solve(true, stop, update)?;
            Ok(Pair {
                rows: [a, b],
                raise: raise.ok_or("A raise is missing.")?,
            })
        }) {
            Ok(job) => Self::Running(job),
            Err(e) => Self::Failed(e),
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, gap: f32) -> bool {
        if let Self::Running(job) = self
            && let Some(answer) = job.poll()
        {
            *self = match answer {
                Ok(pair) => Self::Done(pair),
                Err(e) => Self::Failed(e),
            };
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to answer")));
            ui.ctx().request_discard("See the forced bet");
        }
        let left = r.with_max_x(r.left() + (r.width() * 0.41).clamp(380., 512.));
        let right = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let l = left.shrink(19.);
        let r = right.shrink(21.);
        let (x, y, w) = (l.left(), l.top(), l.width());
        heading(ui, pos2(x, y + 17.), "Always bet 3 bb?", 23., TEXT);
        let felt = rect(x, y + 51., w, (l.height() * 0.255).clamp(130., 210.));
        river_board(ui, felt);
        let intro = "Seat 1 must open for 3 bb with every hand, even when checking is better. Only the raise rule changes between games.";
        let rule = rect(x, felt.bottom() + 15., w, 89.);
        paragraph(ui, rule, intro, MUTED);
        readout(ui, rule, "always", || format!("Always bet 3 bb? {intro}"));
        match self {
            Self::Done(pair) => {
                pair.returns(ui, l.with_min_y(rule.bottom()).with_max_y(l.bottom() - 58.));
                pair.response(ui, r);
            }
            Self::Running(_) | Self::Failed(_) => {
                let (msg, col) = match self {
                    Self::Failed(e) => (e.as_str(), CORAL),
                    _ => ("Solving both games on this Mac…", MINT),
                };
                paragraph(ui, r, msg, col);
                readout(ui, r, "forced status", || msg.to_owned());
            }
        }
        let working = matches!(self, Self::Running(_));
        button(
            ui,
            rect(x, l.bottom() - 41., 169., 41.),
            if working {
                "Stop test"
            } else {
                "Back to answer"
            },
            None,
        )
    }
}

impl Pair {
    fn returns(&self, ui: &Ui, r: Rect) {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = "Seat 1’s average return";
        heading(ui, pos2(x, y + 10.), title, 17., TEXT);
        let h = ((r.height() - 73.) * 0.5).clamp(36., 66.);
        for (i, t) in self.rows.iter().enumerate() {
            let row = rect(x, y + 30. + i as f32 * h, w, h - 5.);
            ui.painter().rect_filled(row, 8, WELL);
            let band = row.shrink2(vec2(13., 0.));
            let value = format!("{:.4} bb", t.value);
            label(ui, band.left_center(), RULES[i], 16., TEXT);
            right(ui, band.right_center(), &value, 17., MINT);
            readout(ui, row, ("forced return", i), || {
                format!("{title}. {}. {value}.", RULES[i])
            });
        }
        let change = self.rows[1].value - self.rows[0].value;
        let delta = format!("Change with raises   {change:+.4} bb");
        let foot = rect(x, y + 32. + h * 2., w, 32.);
        crate::desktop::deal::fit(ui, foot, &delta, 16., GOLD);
        readout(ui, foot, "forced change", || delta.clone());
    }

    fn response(&self, ui: &Ui, r: Rect) {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = "After Seat 2 folds";
        heading(ui, pos2(x, y + 16.), title, 23., TEXT);
        let mut summary = format!("{title}. ");
        for (i, t) in self.rows.iter().enumerate() {
            let s = format!(
                "{}   ·   Seat 2 folds {}",
                RULES[i],
                walk::frequency(t.fold_second)
            );
            label(ui, pos2(x, y + 55. + i as f32 * 23.), &s, 15., MUTED);
            summary.push_str(&format!("{s}. "));
        }
        readout(ui, r.with_max_y(y + 94.), "second folds", || {
            summary.clone()
        });
        let pos = |f: f32, h: f32| pos2(x + f * w, y + h);
        heading(ui, pos(0.025, 115.), "Seat 3", 15., MUTED);
        for (f, name) in [(0.512, "Fold"), (0.72, "Call"), (0.975, "Raise to 19 bb")] {
            right(ui, pos(f, 115.), name, 14., MUTED);
        }
        let h = ((r.height() - 319.) / 6.).clamp(32., 61.);
        for (i, t) in self.rows.iter().enumerate() {
            let row = rect(x, y + 133. + i as f32 * h, w, h - 4.);
            ui.painter().rect_filled(row, 7, WELL);
            let fold = walk::frequency(t.fold);
            let call = walk::frequency(t.call);
            let raise = if i == 1 {
                walk::frequency(self.raise.frequency)
            } else {
                "Unavailable".into()
            };
            let mid = row.center().y - y;
            label(ui, pos(0.025, mid), RULES[i], 15., TEXT);
            right(ui, pos(0.512, mid), &fold, 15., TEXT);
            right(ui, pos(0.72, mid), &call, 15., TEXT);
            right(
                ui,
                pos(0.975, mid),
                &raise,
                15.,
                if i == 1 { GOLD } else { MUTED },
            );
            readout(ui, row, ("third", i), || {
                format!(
                    "Seat 3. {}. Fold {fold}. Call {call}. Raise to 19 bb. {raise}.",
                    RULES[i]
                )
            });
        }
        let start = 151. + 2. * h;
        for (i, (title, hands)) in [
            (
                "Seat 3 raises to 19 bb",
                [
                    ("Pocket tens", self.raise.tens),
                    ("Suited A–K", self.raise.suited_ak),
                ],
            ),
            (
                "Seat 1 calls 16 bb more",
                [
                    ("Pocket nines", self.raise.nines),
                    ("Pocket aces", self.raise.aces),
                ],
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let dy = start + i as f32 * (2. * h + 36.);
            heading(ui, pos(0., dy), title, 16., TEXT);
            for (j, (name, p)) in hands.into_iter().enumerate() {
                let mid = dy + 15. + h * (j as f32 + 0.5);
                let bar = rect(x + w * 0.30, y + mid - 5., w * 0.46, 10.);
                ui.painter().rect_filled(bar, 5, WELL);
                if p > 0. {
                    ui.painter().rect_filled(
                        bar.with_max_x(bar.left() + bar.width() * p as f32),
                        5,
                        if i == 0 { GOLD } else { MINT },
                    );
                }
                label(ui, pos(0., mid), name, 15., TEXT);
                let freq = walk::frequency(p);
                right(ui, pos(0.975, mid), &freq, 15., TEXT);
                readout(
                    ui,
                    rect(x, y + mid - h * 0.5, w, h),
                    ("forced hand", i, j),
                    || format!("{title}. {name} {freq}."),
                );
            }
        }
        let note = "Three tens beat three nines or a pair of aces. Suited A–K needs a bluff to win. Holding aces rules out two of the four suited A–K bluffs.";
        let area = r
            .with_min_y(y + start + 4. * h + 57.)
            .with_max_y(r.bottom() - 23.);
        paragraph(ui, area, note, MUTED);
        readout(ui, area, "reason", || note.into());
        let gain = self.rows[0].gain.max(self.rows[1].gain);
        let text =
            format!("Most one seat can still gain under these rules   {gain:.4}% of the pot");
        let foot = r.with_min_y(r.bottom() - 24.);
        crate::desktop::deal::fit(ui, foot, &text, 14., BLUE);
        readout(ui, foot, "forced gain", || text.clone());
    }
}
