use super::*;
use wsolver::postflop::update::METHODS;
use wsolver::table::turn::{RiverBets, TurnStudy};

#[derive(Clone)]
pub(super) struct Setup {
    pub(super) data: TurnStudy,
    budget: Budget,
    tuning: Tuning,
    river: River,
}

impl Setup {
    pub(super) fn check(text: &str) -> Result<Self, String> {
        let data = TurnStudy::from_json(text.as_bytes())?;
        open::Input::check(&data.source.to_json()?)?;
        let budget = Budget::loaded(&data.source.rounds[1], 2)?;
        if !matches!(data.rounds, 16 | 32 | 64 | 128 | 256 | 512)
            || !matches!(data.workers, 1 | 2 | 4 | 6 | 8 | 12 | 16)
            || !matches!(data.memory_mib, 256 | 512 | 1024 | 2048 | 4096 | 8192)
            || !matches!(data.goal_bp, None | Some(1 | 5 | 10 | 50))
        {
            return Err("Use a round count, goal, worker count and memory limit from Solve settings. Other budgets can open in the terminal.".into());
        }
        let tuning = Tuning {
            index: METHODS
                .iter()
                .position(|m| m.2 == data.method)
                .ok_or("Choose a learning method.")?,
            rounds: data.rounds,
            workers: data.workers,
            mb: data.memory_mib,
            goal: data.goal_bp,
        };
        let river = match &data.river {
            RiverBets::MatchTurn => River::Same,
            RiverBets::Checkdown { cached: true } => River::Cached,
            RiverBets::Checkdown { cached: false } => River::Forced,
            RiverBets::Separate(levels) => {
                let m = sizes::Menu::loaded(levels)?;
                if levels.len() == 1
                    && levels[0].common == River::Single.levels(budget.sizes)[0].common
                {
                    River::Single
                } else {
                    River::Custom(m)
                }
            }
        };
        Ok(Self {
            data,
            budget,
            tuning,
            river,
        })
    }

    pub(super) fn open(self, ctx: &Context) -> Session {
        let data = self.data;
        Session::prepare(
            ctx,
            self.budget,
            data.source.example,
            "Back to setup",
            Some((self.tuning, self.river)),
            move |stop| {
                let board = data.rebuild(stop)?.ok_or("Rebuild stopped.")?;
                Ok((board, Ok(data.source)))
            },
        )
    }
}

#[derive(Default)]
pub(super) struct Open {
    text: String,
    review: Option<Result<Setup, String>>,
}

impl Open {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        session: &mut Option<Session>,
    ) -> bool {
        heading(ui, head.left_center(), "Open turn setup", 20., TEXT);
        if button(ui, head.with_min_x(head.right() - 150.), "Examples", None)
            || key(ui, Key::Escape)
        {
            return true;
        }
        let x = area.center().x;
        let l = area.with_max_x(x - 7.);
        let r = area.with_min_x(x + 7.);
        panel(ui, l);
        panel(ui, r);
        let b = l.shrink(24.);
        let a = r.shrink(24.);
        let at = |y| b.min + vec2(0., y);
        let foot = b.with_min_y(b.bottom() - 44.);
        if let Some(review) = &self.review {
            let (title, note, ink) = if review.is_ok() {
                (
                    "Ready to rebuild",
                    "Open turn to train the earlier decisions again. You can still change the bets and memory limit before solving the turn.",
                    MINT,
                )
            } else {
                (
                    "Couldn’t open this setup",
                    "Your text is still here. Check the message, then edit it or paste another turn setup.",
                    CORAL,
                )
            };
            heading(ui, at(10.), title, 19., ink);
            paragraph(ui, b.with_min_y(at(47.).y), note, TEXT);
            let mut speech = format!("{title}. {note}");
            if let Ok(s) = review {
                let pre = &s.data.source.preflop.schedule;
                let flop = &s.data.source.rounds[0].config;
                for (i, (title, detail)) in [
                    (
                        "Preflop",
                        format!(
                            "{} batches, then {} for the reply",
                            pre.opening.batches, pre.reply_batches
                        ),
                    ),
                    (
                        "Flop",
                        format!(
                            "{}    ·    {} batches",
                            method::name(flop.rule),
                            flop.batches
                        ),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let row = rect(b.left(), at(158. + i as f32 * 91.).y, b.width(), 80.);
                    ui.painter().rect_filled(row, 9, WELL);
                    heading(ui, row.left_center() + vec2(15., -13.), title, 16., MINT);
                    label(ui, row.left_center() + vec2(15., 13.), &detail, 15., TEXT);
                    speech += &format!(" {title}. {detail}.");
                }
            }
            let bytes = format!("{} bytes", self.text.len());
            label(ui, foot.left_center(), &bytes, 15., MUTED);
            readout(ui, b.with_max_y(foot.top()), "checked setup", || {
                format!("{speech} {bytes}")
            });
            if button(ui, foot.with_min_x(b.right() - 164.), "Edit text", None) {
                self.review = None;
                ui.ctx().request_discard("Edit the pasted turn");
                return false;
            }
        } else {
            heading(ui, at(10.), "Paste a turn setup", 19., TEXT);
            let note = "Use Copy setup before solving a turn and river together. Check the cards and settings here first.";
            paragraph(ui, b.with_min_y(at(47.).y), note, MUTED);
            let input = b.with_min_y(at(128.).y).with_max_y(foot.top() - 22.);
            if crate::desktop::fields::document(ui, input, "Turn setup text", &mut self.text) {
                self.review = None;
            }
            let bytes = format!("{} bytes", self.text.len());
            label(ui, foot.left_center(), &bytes, 15., MUTED);
            readout(ui, b.with_max_y(input.top()), "turn input", || {
                format!("{note} {bytes}.")
            });
            if button(ui, foot.with_min_x(b.right() - 164.), "Check setup", None) {
                self.review = Some(Setup::check(&self.text));
                ui.ctx().request_discard("Check turn inputs");
            }
        }
        let data = match &self.review {
            Some(Ok(setup)) => setup,
            other => {
                let (title, why, ink) = if let Some(Err(e)) = other {
                    ("Check the setup", e.as_str(), CORAL)
                } else {
                    (
                        "Review before solving",
                        "Checking reads the public cards, bets and limits. Open the turn to rebuild the earlier strategies and review memory before training.",
                        MUTED,
                    )
                };
                heading(ui, a.min + vec2(0., 10.), title, 19., TEXT);
                paragraph(ui, a.with_min_y(a.top() + 47.), why, ink);
                readout(ui, a, "turn preview", || format!("{title}. {why}"));
                return false;
            }
        };
        let action = a.with_min_y(a.bottom() - 44.);
        data.preview(ui, a.with_max_y(action.top() - 16.));
        if button(ui, action, "Open turn", Some(MINT)) {
            *session = Some(data.clone().open(ui.ctx()));
            ui.ctx().request_discard("Rebuild earlier strategies");
        }
        false
    }
}

impl Setup {
    pub(super) fn preview(&self, ui: &Ui, b: Rect) {
        let s = &self.data.source;
        let w = ((b.width() - 68.) / 6.).min(74.);
        let h = w * 1.4;
        let y = b.top() + 38.;
        let split = b.left() + (w + 8.) * 4. + 14.;
        heading(ui, b.min + vec2(0., 10.), "TURN", 14., MINT);
        heading(ui, pos2(split, b.top() + 10.), "EXAMPLE", 14., MINT);
        for (i, &c) in s.board.iter().chain(&s.example).enumerate() {
            let x = if i < 4 {
                b.left() + i as f32 * (w + 8.)
            } else {
                split + (i - 4) as f32 * (w + 8.)
            };
            card(ui, rect(x, y, w, h), c);
        }
        let mut speech = format!(
            "Board {}. Example hand {}.",
            card_names(&s.board),
            card_names(&s.example)
        );
        let start = y + h + 35.;
        let step = ((b.bottom() - start - 6.) / 4.).min(52.);
        let goal = self
            .tuning
            .goal()
            .map_or("Fixed rounds".into(), |v| format!("Goal {v}"));
        let cpu = if self.tuning.workers == 1 {
            "1 worker".into()
        } else {
            format!("{} workers", self.tuning.workers)
        };
        let lines = [
            format!(
                "{} seats    ·    {} preflop moves    ·    {} flop moves",
                s.preflop.game.stacks.len(),
                s.preflop.line.len() + 1,
                s.rounds[0].moves.len()
            ),
            menu_summary("Turn", self.budget.sizes),
            if let River::Custom(m) = self.river {
                menu_summary("River", m)
            } else {
                self.river.label().to_owned()
            },
            format!(
                "{}    ·    {} rounds    ·    {goal}",
                self.tuning.label(),
                self.tuning.rounds
            ),
            format!("{cpu}    ·    {} MiB", self.tuning.mb),
        ];
        for (i, line) in lines.iter().enumerate() {
            label(
                ui,
                pos2(b.left(), start + step * i as f32),
                line,
                15.,
                if i == 3 { MINT } else { TEXT },
            );
            speech += &format!(" {line}.");
        }
        readout(ui, b, "turn setup summary", || speech.clone());
    }
}

fn menu_summary(label: &str, m: sizes::Menu) -> String {
    let s = m.summary(2);
    if s.chars().count() <= 40 {
        return format!("{label}    ·    {s}");
    }
    let levels = m.levels(2);
    format!(
        "{label}    ·    {} opening sizes    ·    Up to {} raises",
        levels[0].common.len(),
        levels.len() - 1
    )
}
