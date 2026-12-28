//! Compare one public decision in the unedited river game.
use super::*;
use view::{SEATS, movement, note, title};
use wsolver::{
    Stop,
    navigation::{Choice, Kind},
    postflop::sharing::Mode,
    reports::sizes::{Issue, LineMeasurement, Loss, Options, Suggestion, simplify_at},
};

pub(super) fn aggressive(c: &Choice) -> bool {
    matches!(c.action.kind, Kind::Bet | Kind::Raise | Kind::AllIn)
}

pub(super) struct Trial {
    selected: BTreeSet<String>,
    limit: String,
    return_to: Id,
    entering: bool,
    pub answer: Option<Answer>,
}

pub(super) struct Answer {
    rows: Vec<Row>,
    suggestion: Suggestion,
    margin: f64,
    required_mib: Option<usize>,
}

struct Row {
    kept: Vec<String>,
    cuts: BTreeSet<Vec<String>>,
    loss: Option<Loss>,
    result: Result<LineMeasurement, Issue>,
}

impl Editor {
    pub(super) fn leave_trial(&mut self, ui: &Ui) {
        if let Some(trial) = self.trial.take() {
            self.error = None;
            let target = if self.game.as_ref().is_some_and(|g| !g.cuts.is_empty()) {
                ui.make_persistent_id("Compare lines")
            } else {
                trial.return_to
            };
            ui.memory_mut(|m| m.request_focus(target));
            ui.ctx().request_discard("Return to line editor");
        }
    }
}

impl Trial {
    pub(super) fn new(d: &Decision, return_to: Id) -> Self {
        let selected = d
            .choices
            .iter()
            .filter(|c| aggressive(c))
            .take(2)
            .map(|c| c.key.clone())
            .collect();
        Self {
            selected,
            return_to,
            limit: "0.1".into(),
            entering: true,
            answer: None,
        }
    }

    pub(super) fn limit(&mut self, ui: &mut Ui, r: Rect) -> (bool, bool) {
        let name = "Max loss from street start (bb)";
        let id = ui.make_persistent_id(name);
        let enter = ui.is_enabled()
            && ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if std::mem::take(&mut self.entering) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        label(ui, r.min + vec2(0., 52.), name, 14., TEXT);
        let changed = fields::input(
            ui,
            rect(r.right() - 92., r.top() + 36., 92., 33.),
            name,
            &mut self.limit,
            false,
        );
        ui.ctx().accesskit_node_builder(id, |n| n.set_label(name));
        if self.limit.len() > 48 {
            self.limit.clear();
        }
        (changed, enter)
    }

    pub(super) fn run(&self, ctx: Context, game: &Game) -> Result<Job<Reply>, String> {
        let limit = self
            .limit
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.)
            .ok_or("Enter a maximum loss of 0 bb or more, such as 0.1.")?;
        if self.selected.is_empty() {
            return Err("Choose Test for at least one bet or raise.".into());
        }
        let spot = game.draft.configured()?;
        let d = &game.decisions[game.current];
        let (path, actor, keys) = (d.line.clone(), d.player, self.selected.clone());
        let options = Options {
            schedule: game.methods.0[0],
            sharing: if game.share {
                Mode::Suits
            } else {
                Mode::Physical
            },
            max_seconds: Options::default().max_seconds,
        };
        Job::start(ctx, move |cancel, trace| {
            let tree = Tree::new(spot)?;
            let line = path.iter().map(String::as_str).collect::<Vec<_>>();
            let edits = keys
                .iter()
                .map(|k| tree.removal(&line, actor, k))
                .collect::<Result<Vec<_>, _>>()?;
            trace.lock().unwrap().size_checks = vec![None; 1 << edits.len()];
            let report = simplify_at(&tree, &edits, limit, options, cancel, |i, p| {
                trace.lock().unwrap().size_checks[i] = Some(p);
            })?;
            let required_mib = report
                .rows
                .iter()
                .filter_map(|row| row.quote.as_ref())
                .filter(|q| !q.fits_with_reports())
                .map(|q| q.with_reports_bytes.div_ceil(1024 * 1024))
                .max();
            // Keep original paths for the editor. Projected columns can move.
            let rows = report
                .rows
                .into_iter()
                .map(|r| Row {
                    kept: r.kept.iter().map(|c| movement(c.choice)).collect(),
                    cuts: r
                        .removed
                        .iter()
                        .map(|cut| {
                            let mut action = path.clone();
                            action.push(cut.choice().key.clone());
                            action
                        })
                        .collect(),
                    loss: r.loss_bb,
                    result: match &r.quote {
                        Some(q) if !q.fits_with_reports() => {
                            Err(Issue::Failed("Over memory limit".into()))
                        }
                        Some(_) if required_mib.is_some() => Err(Issue::Failed("Skipped".into())),
                        _ => r.result,
                    },
                })
                .collect();
            Ok(Reply::Tested(Answer {
                rows,
                suggestion: report.suggestion,
                margin: report.margin_bb,
                required_mib,
            }))
        })
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        game: &mut Game,
        job: Option<&Job<Reply>>,
        error: &mut Option<String>,
    ) -> bool {
        let d = &game.decisions[game.current];
        let seat = SEATS[d.player];
        let path = if d.line.is_empty() {
            "Street start".into()
        } else {
            game.path_name(&d.line)
        };
        ui.label(title(format!("{seat} to act   ·   {path}")));
        if let Some(job) = job {
            let trace = job.trace.lock().unwrap();
            let checks = &trace.size_checks;
            if job.stopping() {
                ui.label("Stopping…");
            } else if let Some((i, Some(p))) =
                checks.iter().enumerate().rev().find(|(_, p)| p.is_some())
            {
                ui.label(format!(
                    "Testing menu {} of {}   ·   Round {}   ·   Gap {:.4}% of pot",
                    i + 1,
                    checks.len(),
                    p.iterations,
                    p.exploitability_pct
                ));
            } else {
                ui.label("Checking setup and memory for all menus…");
            }
        } else if let Some(answer) = &self.answer {
            if let Some(row) = answer.show(ui, seat) {
                game.cuts.clone_from(&row.cuts);
                return true;
            }
        } else {
            if self.choices(ui, d) {
                *error = None;
            }
            if let Some(message) = error {
                ui.colored_label(CORAL, message.as_str());
            }
        }
        false
    }

    fn choices(&mut self, ui: &mut Ui, d: &Decision) -> bool {
        ui.label("Test one or two sizes for removal. Only this decision changes.");
        let mut changed = false;
        let paid = d.choices[0].action.amount;
        let w = (ui.available_width() - 60.) / 4.;
        Grid::new("sizes to try")
            .spacing([20., 7.])
            .min_col_width(w)
            .min_row_height(28.)
            .show(ui, |ui| {
                for label in ["Move (bb)", "Add now (bb)", "Try removing", "Always keep"] {
                    ui.add_sized([w, 21.], Label::new(note(label)));
                }
                ui.end_row();
                for c in &d.choices {
                    ui.add_sized(
                        [w, 30.],
                        Label::new(RichText::new(movement(c)).font(bold(15.))).wrap(),
                    )
                    .on_hover_text(format!("Exact action   {}", c.key));
                    ui.add_sized([w, 30.], Label::new(display_chips(c.action.amount - paid)));
                    if aggressive(c) {
                        let test = self.selected.contains(&c.key);
                        let name = if c.action.kind == Kind::AllIn {
                            "shove".into()
                        } else {
                            display_chips(c.action.amount)
                        };
                        let can_add = test || self.selected.len() < 2;
                        if ui
                            .add_enabled(
                                can_add,
                                Button::selectable(test, format!("Test {name}"))
                                    .min_size(vec2(w, 30.)),
                            )
                            .clicked()
                        {
                            changed |= self.selected.insert(c.key.clone());
                        }
                        if ui
                            .add_sized([w, 30.], Button::selectable(!test, format!("Keep {name}")))
                            .clicked()
                        {
                            changed |= self.selected.remove(&c.key);
                        }
                    } else {
                        ui.add_sized([w, 30.], Label::new(note("—")));
                        ui.add_sized([w, 30.], Label::new(note("Always in")));
                    }
                    ui.end_row();
                }
            });
        ui.separator();
        let fixed = if d.choices[0].action.kind == Kind::Check {
            "Check is always available for free."
        } else {
            "Fold and call are always available."
        };
        ui.colored_label(
            MINT,
            format!("{} selected   ·   {fixed}", self.selected.len()),
        );
        if self.selected.len() == 2 && d.choices.iter().filter(|c| aggressive(c)).count() > 2 {
            ui.label(note(
                "To test a different size, choose Keep for one of the two selected sizes first.",
            ));
        }
        ui.label(format!("Set how much EV {} can give up from the start of the river, averaged over all legal deals.",SEATS[d.player]));
        ui.label(note("Both players train again for each menu. No rake or locks. Up to 60 s total. Study stays unchanged."));
        changed
    }
}

impl Row {
    fn cells(&self, current: bool) -> ([String; 4], bool) {
        let (reach, stop, hit) = match &self.result {
            Ok(m) => {
                let reason = match m.value.stopped {
                    Stop::Target => "Target met",
                    Stop::Iterations => "Round limit",
                    Stop::Deadline => "Time limit",
                };
                let reach = if m.reach == 0. {
                    "Unreached".into()
                } else {
                    results::percent(m.reach)
                };
                let gap = results::number(m.value.progress.exploitability_pct, 4);
                (
                    reach,
                    format!("{reason} · {gap}%"),
                    m.value.stopped == Stop::Target,
                )
            }
            Err(issue) => {
                let reason = match issue {
                    Issue::Cancelled => "Cancelled",
                    Issue::Budget => "Out of time",
                    Issue::Failed(msg) => msg,
                };
                ("—".into(), reason.to_owned(), false)
            }
        };
        let loss = match self.loss {
            Some(_) if current => "Reference".into(),
            Some(l) => {
                // Round out so the displayed interval still contains the estimate.
                let low = (l.lower * 1e5).floor() / 1e5;
                let high = (l.upper * 1e5).ceil() / 1e5;
                format!("{} – {}", results::number(low, 5), results::number(high, 5))
            }
            None => "Unavailable".into(),
        };
        let label = if current {
            let (first, rest) = self.kept.split_at(self.kept.len() / 2);
            format!("Current   ·   {}\n{}", first.join(" · "), rest.join(" · "))
        } else {
            self.kept.join(" · ")
        };
        ([label, reach, loss, stop], hit)
    }
}

impl Answer {
    fn show(&self, ui: &mut Ui, seat: &str) -> Option<&Row> {
        let memory = self.required_mib.map(|mib| format!(
            "These menus need at least {mib} MiB with reports. Raise the memory limit or try a smaller setup."
        ));
        let (headline, reason, color, pick) = match self.suggestion {
            Suggestion::Smaller(i) => (
                format!("Smallest menu within budget   ·   {}", self.rows[i].kept.join(" · ")),
                if i == 1 {
                    "The upper loss estimate fits your limit with every tested size removed."
                } else {
                    "The upper estimate fits. Even the low estimate for each smaller menu exceeds your limit."
                },
                MINT,
                Some(i),
            ),
            Suggestion::KeepOriginal => (
                "Keep the current menu".into(),
                "Even the lowest estimated cost of each smaller menu exceeds your limit.",
                MINT,
                None,
            ),
            Suggestion::Inconclusive => (
                "No clear minimum".into(),
                "The bounds don’t settle which menu fits. Try a lower gap target or change the loss limit.",
                GOLD,
                None,
            ),
            Suggestion::Partial => (
                "Incomplete comparison".into(),
                memory.as_deref().unwrap_or("Every menu must hit the target. Check the stop reasons and adjust the limits before retrying."),
                GOLD,
                None,
            ),
        };
        ui.label(title(headline).color(color));
        ui.label(reason);
        ui.separator();
        let widths = [0.38, 0.11, 0.235, 0.275].map(|f| f * (ui.available_width() - 24.));
        Grid::new("river menus")
            .spacing([8., 8.])
            .min_col_width(0.)
            .show(ui, |ui| {
                for (w, text) in widths.into_iter().zip([
                    "Moves kept (bb)",
                    "Reach",
                    "EV loss (bb)",
                    "Stop · gap (% pot)",
                ]) {
                    ui.add_sized([w, 20.], Label::new(note(text)).wrap());
                }
                ui.end_row();
                for (i, row) in self.rows.iter().enumerate() {
                    let (cells, hit) = row.cells(i == 0);
                    let color = if !hit {
                        GOLD
                    } else if pick == Some(i) {
                        MINT
                    } else {
                        TEXT
                    };
                    for (w, text) in widths.into_iter().zip(cells) {
                        ui.add_sized(
                            [w, 36.],
                            Label::new(RichText::new(text).color(color)).wrap(),
                        );
                    }
                    ui.end_row();
                }
            });
        ui.separator();
        let apply = if let Some(i) = pick {
            ui.horizontal_wrapped(|ui| {
                ui.label("Apply this menu here? Reset edits restores every move.");
                ui.add_sized(
                    [154., 32.],
                    Button::new(RichText::new("Apply to editor").font(bold(15.)).color(BG))
                        .fill(MINT),
                )
                .clicked()
            })
            .inner
            .then_some(&self.rows[i])
        } else {
            None
        };
        ui.label(note(format!("{seat}’s estimated EV loss covers all deals from the river start. Reach is the share arriving here. Both players retrain. Each gap uses only that menu’s moves.")));
        let margin = results::number(self.margin, 6);
        ui.label(note(format!(
            "Loss includes one approximate f32 allowance of {margin} bb. No rake."
        )));
        apply
    }
}
