use super::*;
use results::{number, percent};
use wsolver::{
    Stop,
    navigation::{Choice, Kind, Next},
};

pub(super) const SEATS: [&str; 2] = ["OOP", "IP"];

pub(super) fn title(s: impl Into<String>) -> RichText {
    RichText::new(s).font(bold(19.)).color(TEXT)
}

pub(super) fn note(s: impl Into<String>) -> RichText {
    RichText::new(s).size(14.).color(MUTED)
}

fn link(ui: &mut Ui, width: f32, text: String) -> bool {
    let response = ui.add_sized(
        [width, 30.],
        Button::new(RichText::new(text).font(bold(14.)))
            .wrap()
            .corner_radius(7),
    );
    if response.has_focus() {
        outline(ui, response.rect.expand(2.), 9, TEXT);
    }
    response.clicked()
}

pub(super) fn movement(c: &Choice) -> String {
    match c.action.kind {
        Kind::Call => "Call".into(),
        Kind::Raise => format!("Raise to {}", display_chips(c.action.amount)),
        _ => study_action(&c.action, c.column).0,
    }
}

impl Game {
    pub(super) fn path_name(&self, path: &[String]) -> String {
        let mut at = 0;
        let mut labels = Vec::new();
        for key in path {
            let d = &self.decisions[at];
            let c = d.choice(key).expect("path in original tree");
            labels.push(format!("{} {}", SEATS[d.player], movement(c)));
            if let Next::Decision(next) = c.next {
                at = next;
            }
        }
        labels.join("   /   ")
    }

    fn menu(
        &mut self,
        ui: &mut Ui,
        pair: Option<&[Summary; 2]>,
        trial: &mut Option<trial::Trial>,
    ) -> bool {
        let d = &self.decisions[self.current];
        let seat = SEATS[d.player];
        // Check or fold retains exactly the actor's previous commitment.
        let paid = d.choices[0].action.amount;
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(title(format!("{seat} to act")));
            if let Some((_, parent)) = d.line.split_last() {
                if ui.button("Back one step").clicked() {
                    self.current = self
                        .decisions
                        .iter()
                        .position(|x| x.line == parent)
                        .unwrap();
                }
                if ui.button("Street start").clicked() {
                    self.current = 0;
                }
            }
            ui.label(note(format!("{} removed", self.cuts.len())));
            if self.draft.board.len() == 5
                && self.cuts.is_empty()
                && d.choices.iter().any(trial::aggressive)
            {
                let try_here = ui.add_sized(
                    [174., 28.],
                    Button::new(
                        RichText::new("Try fewer sizes here")
                            .font(bold(15.))
                            .color(MINT),
                    ),
                );
                if try_here.clicked() {
                    *trial = Some(trial::Trial::new(d, try_here.id));
                    ui.ctx().request_discard("Choose river sizes");
                }
            }
        });
        if d.line.is_empty() {
            ui.label(note("Street start   ·   OOP acts first. IP acts second."));
        } else {
            ui.colored_label(MINT, self.path_name(&d.line));
        }
        let mixes = pair.map(|p| p.each_ref().map(|s| s.lines.get(&d.line)));
        if let Some(m) = mixes {
            let reach = m.map(|v| v.map_or("Unreached".into(), |v| percent(v.reach)));
            ui.label(note(format!(
                "Deals reaching here   ·   Wide {}   ·   Edited {}     |     Mix for this line below",
                reach[0], reach[1]
            )));
        } else {
            ui.label(note(
                if !self.cuts.is_empty() && self.draft.board.len() == 5 {
                    "Compare your edits, or restore all removed moves before trying fewer sizes."
                } else if self.draft.board.len() != 5 {
                    "Edit individual moves here. To test smaller menus, start on the river."
                } else if !d.choices.iter().any(trial::aggressive) {
                    "No bet or raise to test here. Follow a different line to try fewer sizes."
                } else {
                    "Remove a move for every hand here. Follow a move to edit its replies."
                },
            ));
        }
        let spacing = 8.;
        let width = ui.available_width() - 5. * spacing;
        let columns = [0.22, 0.13, 0.13, 0.14, 0.20, 0.18].map(|w| width * w);
        Grid::new(("line actions", d.index))
            .spacing([spacing, 6.])
            .min_row_height(23.)
            .show(ui, |ui| {
                for (w, name) in columns.into_iter().zip([
                    "Move (bb)",
                    "Add now",
                    "Wide",
                    "Edited",
                    "Edit here",
                    "Next",
                ]) {
                    ui.add_sized([w, 23.], Label::new(note(name)));
                }
                ui.end_row();
                for c in &d.choices {
                    let cell = |ui: &mut Ui, col: usize, text: RichText| {
                        ui.add_sized([columns[col], 30.], Label::new(text).wrap())
                    };
                    let path = match c.next {
                        Next::Decision(i) => Some(&self.decisions[i].line),
                        _ => None,
                    };
                    let removed = path.is_some_and(|p| self.cuts.contains(p));
                    let amount = display_chips(c.action.amount);
                    let color = if removed { MUTED } else { TEXT };
                    let name = RichText::new(movement(c)).font(bold(15.)).color(color);
                    cell(ui, 0, if removed { name.strikethrough() } else { name })
                        .on_hover_text(format!("Exact action   {}", c.key));
                    let cost = display_chips(c.action.amount - paid);
                    cell(ui, 1, RichText::new(cost).color(color));
                    for i in 0..2 {
                        let mix = if i == 1 && removed {
                            "Removed".into()
                        } else if let Some(m) = mixes {
                            m[i].map_or("—".into(), |v| percent(v.frequencies[&c.key]))
                        } else {
                            "—".into()
                        };
                        let ink = if i == 1 && !removed { MINT } else { color };
                        cell(ui, i + 2, RichText::new(mix).color(ink));
                    }
                    let cut = path
                        .filter(|_| matches!(c.action.kind, Kind::Bet | Kind::Raise | Kind::AllIn));
                    match cut {
                        None => {
                            cell(ui, 4, note("Always in"));
                        }
                        Some(p) if !removed && self.cuts.iter().any(|cut| cut.starts_with(p)) => {
                            cell(ui, 4, note("Edits below"))
                                .on_hover_text("Restore the edits after this move first.");
                        }
                        Some(p) => {
                            let verb = if removed { "Restore" } else { "Remove" };
                            if link(ui, columns[4], format!("{verb} {amount}")) {
                                if !self.cuts.remove(p) {
                                    self.cuts.insert(p.clone());
                                }
                                changed = true;
                            }
                        }
                    }
                    if let Next::Decision(next) = c.next
                        && !removed
                    {
                        let after = if c.action.kind == Kind::Check {
                            "check"
                        } else {
                            &amount
                        };
                        if link(ui, columns[5], format!("After {after}")) {
                            self.current = next;
                        }
                    } else {
                        cell(
                            ui,
                            5,
                            note(match c.next {
                                Next::Deal { .. } => "Next card",
                                Next::Showdown => "Showdown",
                                Next::Fold => "End",
                                Next::Decision(_) => "—",
                            }),
                        );
                    }
                    ui.end_row();
                }
            });
        if self.current != d.index || changed {
            ui.ctx().request_discard("Update betting line");
        }
        changed
    }
}

impl Editor {
    pub(super) fn output(&mut self, ui: &mut Ui, area: Rect) {
        panel(ui, area);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area.shrink(17.)));
        inner.spacing_mut().item_spacing.y = 7.;
        inner.visuals_mut().widgets.inactive.weak_bg_fill = rgb(34, 44, 60);
        inner.style_mut().override_font_id = Some(FontId::proportional(15.));
        if let (Some(trial), Some(game)) = (&mut self.trial, &mut self.game) {
            let apply = ScrollArea::vertical()
                .id_salt(("try sizes", trial.answer.is_some(), game.current))
                .show(&mut inner, |ui| {
                    trial.show(ui, game, self.job.as_ref(), &mut self.error)
                })
                .inner;
            if apply {
                self.leave_trial(ui);
            }
            return;
        }
        ScrollArea::vertical()
            .id_salt("line report")
            .show(&mut inner, |ui| {
                if let Some(game) = &mut self.game {
                    let changed = ui.add_enabled_ui(self.job.is_none(), |ui| {
                        game.menu(ui, self.result.as_deref(), &mut self.trial)
                    });
                    if changed.inner {
                        self.clear();
                        return;
                    }
                    ui.separator();
                }
                if let Some(job) = &self.job {
                    status(ui, job);
                } else if let Some(error) = &self.error {
                    ui.colored_label(CORAL, error);
                } else if let Some(game) = &self.game {
                    if let Some(pair) = &self.result {
                        report(ui, pair, game.draft.spot.pot.into());
                    } else {
                        guide(ui, game);
                    }
                    if !game.cuts.is_empty() {
                        ui.collapsing("Removed moves", |ui| {
                            for path in &game.cuts {
                                ui.label(game.path_name(path));
                            }
                        });
                    }
                }
            });
    }
}

fn status(ui: &mut Ui, job: &Job<Reply>) {
    if job.stopping() {
        ui.label(title("Stopping…"));
        return;
    }
    let trace = job.trace.lock().unwrap().clone();
    let stage = trace
        .runs
        .iter()
        .filter(|run| run.started.is_some())
        .count();
    ui.label(title(
        [
            "Checking setup and memory…",
            "Training wide menu…",
            "Training edited menu…",
        ][stage],
    ));
    for (run, name) in trace.runs.iter().zip(["Wide", "Edited"]) {
        if let Some(p) = run.points.last() {
            ui.label(format!(
                "{name}   ·   Round {}   ·   Gap {:.4}% of pot   ·   {:.2} s",
                p.iterations, p.exploitability_pct, p.seconds
            ));
        }
    }
}

fn guide(ui: &mut Ui, game: &Game) {
    ui.label(title("What does a smaller menu cost?"));
    if game.draft.source == "River demo" && game.cuts.is_empty() {
        ui.label("Try Remove 30 at the start, then Compare lines. To change just one raise, choose After check, then After 5.");
    }
    ui.label("Wide keeps every move. Edited drops sizes only where you remove them. Both players train again from the street start. No hands are locked.");
    ui.label(note(
        "Compact f32   ·   Limits apply per solve. Study and the lab setup stay unchanged.",
    ));
}

fn report(ui: &mut Ui, pair: &[Summary; 2], pot: f64) {
    let [wide, edited] = pair;
    let [a, b] = wide.bounds(pot);
    let [c, d] = edited.bounds(pot);
    let delta = |seat: usize| {
        let v = edited.progress.ev[seat] - wide.progress.ev[seat];
        if v.abs() < 0.0005 {
            "~0".to_string()
        } else {
            format!("{v:+.3}")
        }
    };
    ui.label(title("Street-start EV   ·   bb"));
    Grid::new("line values")
        .spacing([16., 6.])
        .max_col_width(147.)
        .show(ui, |ui| {
            for s in [
                "Menu",
                "OOP",
                "IP",
                "OOP bounds",
                "Gap (% pot)",
                "Stop · round",
            ] {
                ui.label(note(s));
            }
            ui.end_row();
            for (name, s) in ["Wide", "Edited"].into_iter().zip(pair) {
                let p = s.progress;
                ui.strong(name);
                for ev in p.ev {
                    ui.label(number(ev, 3));
                }
                let [lo, hi] = s.bounds(pot);
                ui.label(interval(lo, hi));
                ui.label(number(p.exploitability_pct, 4));
                let (reason, color) = match s.stop {
                    Stop::Target => ("Target met", MINT),
                    Stop::Iterations => ("Round limit", GOLD),
                    Stop::Deadline => ("Time limit", GOLD),
                };
                ui.colored_label(color, format!("{reason} · {}", p.iterations));
                ui.end_row();
            }
        });
    ui.colored_label(
        MINT,
        format!(
            "Edited − wide   ·   OOP {} bb   ·   IP {} bb   ·   OOP bounds {}",
            delta(0),
            delta(1),
            interval(c - b, d - a)
        ),
    );
    if pair.iter().any(|s| s.stop != Stop::Target) {
        ui.colored_label(
            GOLD,
            "Provisional · Target missed. Try more rounds or a smaller setup.",
        );
    }
    ui.label(note(
        "Bounds use best responses within each menu. If the change spans zero, its sign is unclear.",
    ));
    let size = |s: &Summary| {
        format!(
            "{} nodes · {} bytes",
            bytes(s.quote.physical_nodes),
            bytes(s.quote.with_reports_bytes)
        )
    };
    ui.label(note(format!(
        "With reports   ·   Wide {}   ·   Edited {}",
        size(wide),
        size(edited)
    )))
    .on_hover_text(
        "Physical tree nodes and logical solver bytes including reports. App memory can be higher.",
    );
}

fn interval(lo: f64, hi: f64) -> String {
    format!(
        "[{:.3}, {:.3}]",
        (lo * 1000.).floor() / 1000. + 0.,
        (hi * 1000.).ceil() / 1000. + 0.
    )
}
