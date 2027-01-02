use super::{
    draft::{Draft, STREETS},
    spots::{Spot, Work},
};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;

pub(super) enum Command {
    Setups,
    Back,
    Solve(Box<Spot>),
    Compare(Box<Spot>),
    Stay,
}

pub(super) struct Status<'a> {
    pub progress: Option<super::spots::Progress>,
    pub retained: Option<&'a str>,
    pub error: &'a mut Option<String>,
    pub generation: u64,
}

fn capacity(
    spot: &Spot,
    plan: wsolver::equity::omaha::postflop::SolveEstimate,
) -> Result<(), String> {
    let fit = spot.train_options();
    let total = plan.total_bytes.div_ceil(1 << 20);
    if plan.layout.work > spot.limits().max_work
        && !spot.work.expanded()
        && plan.layout.work <= 500_000_000
    {
        return Err(format!(
            "{total} MiB total. Choose 2B for more setup work or reduce hands or sizes."
        ));
    }
    if plan.layout.work > spot.limits().max_work {
        return Err(format!(
            "{total} MiB total. Too much setup work. Use fewer hands or bet sizes."
        ));
    }
    if plan.training.work > fit.max_work {
        let needed = plan.training.work.div_ceil(1_000_000);
        let cap = fit.max_work / 1_000_000;
        let next = if !spot.work.expanded() && needed <= 2000 {
            "Choose 2B or cut rounds."
        } else {
            "Choose 5 min or cut rounds."
        };
        return Err(format!(
            "{total} MiB total. Training needs {needed}M work units at a {cap}M limit. {next}"
        ));
    }
    if plan.training.total_bytes > fit.max_bytes {
        let amount = plan.training.total_bytes.div_ceil(1 << 20);
        if spot.local_training_bytes.is_none() && total <= wsolver::MAX_SOLVE_MIB {
            return Err(format!(
                "Training needs {amount} MiB, above 48 MiB. Allow {total} MiB with deals. Review the limit before solving."
            ));
        }
        return Err(format!(
            "{total} MiB total. This exceeds the local limit. Use fewer hands or bet sizes."
        ));
    }
    Ok(())
}

impl Draft {
    // Try the exact same ranges, game, horizon and worker count. A button
    // changes the displayed limits and always leaves starting the run to the user.
    fn offer(&self, message: &mut String) -> Option<(bool, Work, usize)> {
        if self.local && self.work == Work::Timed {
            return None;
        }
        let mut next = self.clone();
        next.local = true;
        next.work = Work::Timed;
        let (mut spot, nodes) = next.spot().ok()?;
        let plan = spot.quote().ok()?;
        if let Err(reason) = capacity(&spot, plan) {
            *message = reason;
            return None;
        }
        let mib = plan.total_bytes.div_ceil(1 << 20);
        if plan.deals.worlds > wsolver::equity::omaha::deals::MAX_WORLDS
            || plan.layout.work > 500_000_000
        {
            let pairs = plan.deals.worlds / plan.deals.estimate.runouts_per_pair;
            *message = format!(
                "{pairs} legal pairs · {mib} MiB total. Use 5 min with the local limit. Review before solving."
            );
            return Some((true, Work::Timed, mib));
        }
        spot.work = self.work;
        spot.local_training_bytes = None;
        let old = spot.train_options();
        let local = self.local
            || plan.deals.estimate.build_bytes > spot.deal_bytes()
            || plan.training.total_bytes > old.max_bytes;
        let work = if plan.training.work > Work::Full.limit() {
            Work::Timed
        } else if nodes > self.work.nodes()
            || plan.layout.work > spot.limits().max_work
            || plan.training.work > old.max_work
        {
            Work::Full
        } else {
            self.work
        };
        (local != self.local || work != self.work).then_some((local, work, mib))
    }

    fn warning(
        &mut self,
        ui: &mut Ui,
        status: Rect,
        action: Rect,
        mut message: String,
        error: &mut Option<String>,
    ) {
        if let Some((local, work, mib)) = self.offer(&mut message) {
            let option = match (local != self.local, work != self.work) {
                (true, true) if work == Work::Timed => {
                    message = format!(
                        "{mib} MiB total. Use the 8 GiB local limit and up to 5 min of training. Review the settings before solving."
                    );
                    "5 min + local"
                }
                (false, true) if work == Work::Timed => "Use 5 min",
                (true, true) => {
                    message = format!(
                        "{mib} MiB total. Set memory to 8 GiB local and the work cap to 2B to fit this game."
                    );
                    "Use both limits"
                }
                (true, false) => "Use local limit",
                (false, true) => "Use 2B work",
                _ => unreachable!(),
            };
            if button(ui, action, option, Some(BLUE)) && !super::practice::repeated(ui) {
                self.local = local;
                self.work = work;
                *error = None;
                ui.ctx().request_discard("Review Omaha limits");
            }
        }
        paragraph(ui, status, &message, GOLD);
        super::announce(ui, status, || message.clone());
    }

    pub fn edit(&mut self, ui: &mut Ui, body: Rect, gap: f32, status: Status<'_>) -> Command {
        let Status {
            progress,
            retained,
            error,
            generation,
        } = status;
        let form = body.with_max_y(body.bottom() - gap - 68.);
        let x = form.center().x - gap / 2.;
        let left = form.with_max_x(x);
        let right = form.with_min_x(x + gap);
        let foot = body.with_min_y(form.bottom() + gap);
        for panel_rect in [left, right, foot] {
            panel(ui, panel_rect);
        }
        let mut form_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(form)
                .id_salt(("Omaha fields", generation)),
        );
        if progress.is_some() {
            form_ui.disable();
        } else if let Some(opening) = self.opening {
            ui.memory_mut(|m| {
                if ["From blinds", "Edit game"]
                    .iter()
                    .any(|s| m.has_focus(ui.make_persistent_id(s)))
                {
                    m.request_focus(form_ui.make_persistent_id(opening.title()));
                }
            });
        }
        let size_panel = right.shrink(18.);
        if progress.is_none()
            && self.picker.is_none()
            && button(
                &form_ui,
                rect(size_panel.right() - 116., size_panel.top(), 116., 33.),
                "My setups",
                None,
            )
        {
            return Command::Setups;
        }
        let compare = progress.is_none()
            && self.picker.is_none()
            && button(
                &form_ui,
                rect(size_panel.right() - 246., size_panel.top(), 122., 33.),
                "Compare bets",
                Some(BLUE),
            );
        let mut changed = self.cards(&mut form_ui, left.shrink(18.));
        changed |= self.betting(&mut form_ui, size_panel);
        changed |= self.pick_training(ui.ctx());
        if changed {
            *error = None;
        }
        let y = foot.center().y;
        if button(
            ui,
            rect(foot.right() - 256., y - 20., 96., 40.),
            "Cancel",
            None,
        ) {
            return Command::Back;
        }
        let status = foot.shrink2(vec2(18., 4.)).with_max_x(foot.right() - 274.);
        if let Some(last) = retained {
            label(ui, status.min + vec2(0., 50.), last, 13., MUTED);
            readout(
                ui,
                status.with_min_y(status.top() + 40.),
                "last result",
                || last.to_owned(),
            );
        }
        let status = status.with_max_y(status.top() + 40.);
        if let Some(training) = progress {
            let stage = if training.rounds == 0 {
                "Preparing the game"
            } else {
                "Training"
            };
            let budget = training.summary(&self.rounds);
            let offset = if training.rounds == 0 { 186. } else { 82. };
            Spinner::new().color(MINT).paint_at(
                ui,
                Rect::from_center_size(status.left_center() + vec2(10., 0.), vec2(20., 20.)),
            );
            let at = status.min + vec2(32., 10.);
            heading(ui, at, stage, 15., MINT);
            label(ui, at + vec2(offset, 0.), &budget, 14., TEXT);
            let note = "Fresh solve  ·  Cancel keeps your line. A new result replaces it.";
            label(ui, at + vec2(0., 20.), note, 14., TEXT);
            super::announce(ui, status, || format!("{stage}. {note}"));
            readout(
                ui,
                status.with_min_x(at.x + offset).with_max_y(at.y + 10.),
                "round budget",
                || budget.clone(),
            );
            return Command::Stay;
        }
        let action = rect(foot.right() - 148., y - 20., 130., 40.);
        let spot = self.spot();
        if compare && let Ok((spot, _)) = spot {
            *error = None;
            return Command::Compare(Box::new(spot));
        }
        let checked = spot.and_then(|(mut spot, nodes)| {
            let plan = spot.quote()?;
            capacity(&spot, plan)?;
            Ok((spot, nodes, plan))
        });
        let (spot, nodes, plan) = match checked {
            Ok(next) => next,
            Err(message) => {
                self.warning(ui, status, action, message, error);
                return Command::Stay;
            }
        };
        let submit = button(ui, action, "Solve game", Some(MINT));
        if let Some(msg) = error.as_ref()
            && !submit
            && !compare
        {
            paragraph(ui, status, msg, GOLD);
            super::announce(ui, status, || msg.clone());
            return Command::Stay;
        }
        if submit {
            return Command::Solve(Box::new(spot));
        }
        let quote = format!(
            "{:?}   ·   {}   ·   {nodes} nodes   ·   {}",
            spot.game.start,
            spot.lesson,
            spot.counts()
        );
        let size = if status.width() < 855. && quote.len() > 93 {
            13.
        } else {
            15.
        };
        heading(ui, status.min + vec2(0., 10.), &quote, size, MINT);
        readout(
            ui,
            status.with_max_y(status.top() + 20.),
            "deal quote",
            || quote.clone(),
        );
        let limits = spot.work.label();
        let note = format!(
            "{} MiB total · {limits} · Cancel keeps your line.",
            plan.total_bytes.div_ceil(1 << 20)
        );
        label(ui, status.min + vec2(0., 30.), &note, 14., TEXT);
        readout(
            ui,
            status.with_min_y(status.top() + 20.),
            "solve limits",
            || note.clone(),
        );
        Command::Stay
    }

    fn examples(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let p = |y: f32| pos2(r.left(), r.top() + y);
        heading(ui, p(16.), "Edit game", 21., TEXT);
        let training = self.training;
        let mut changed = false;
        for (i, street) in STREETS.into_iter().enumerate() {
            let b = rect(r.right() - 252. + i as f32 * 86., r.top(), 80., 33.);
            if button(ui, b, ["Load flop", "Load turn", "Load river"][i], None) {
                *self = Draft {
                    training,
                    ..Draft::from(&Spot::new(street))
                };
                ui.ctx().request_discard("Load Omaha example");
                changed = true;
            }
        }
        label(ui, p(53.), "Examples", 13., MUTED);
        for (i, title) in ["Turn & river", "Wider turn", "Wide river"]
            .into_iter()
            .enumerate()
        {
            let b = rect(r.right() - 330. + i as f32 * 112., r.top() + 39., 106., 30.);
            if button(ui, b, title, None) {
                *self = match i {
                    0 => Draft::turn_river(),
                    1 => Draft::wider_turn(),
                    _ => Draft::wide_river(),
                };
                self.training = training;
                ui.ctx().request_discard("Load wider Omaha ranges");
                changed = true;
            }
        }
        changed
    }

    fn cards(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let x = r.left();
        let w = r.width();
        let extra = (r.height() - 436.).clamp(0., 300.);
        let linked = self.opening.is_some();
        let mut changed = if let Some(opening) = &mut self.opening {
            opening.edit(ui, r)
        } else {
            self.examples(ui, r)
        };
        let y = r.top() + 153. + extra * 0.3;
        let board_y = if linked {
            y
        } else {
            r.top() + 80. + extra * 0.15
        };
        let board_label = if linked {
            "Flop  ·  3 cards"
        } else {
            "Board  ·  3 to 5 cards"
        };
        label(ui, pos2(x, board_y), board_label, 14., TEXT);
        changed |= fields::named_input(
            ui,
            rect(x, board_y + 14., w - 225., 34.),
            "board",
            if linked { "Flop cards" } else { "Board cards" },
            &mut self.board,
            false,
        );
        if let Ok(board) = self.board() {
            super::cards(ui, pos2(r.right() - 208., board_y), 36., &board, &[]);
        }
        if !linked {
            let col = (w - 20.) / 3.;
            let [a, b] = &mut self.stacks;
            for (i, (title, value)) in [
                ("Pot (chips)", &mut self.pot),
                ("OOP stack", a),
                ("IP stack", b),
            ]
            .into_iter()
            .enumerate()
            {
                let x = x + i as f32 * (col + 10.);
                label(ui, pos2(x, y), title, 14., TEXT);
                changed |=
                    fields::named_input(ui, rect(x, y + 14., col, 34.), title, title, value, false);
            }
        }
        let seats = if linked {
            ["BB · OOP · Acts first", "BTN · IP · Acts second"]
        } else {
            ["OOP  ·  Acts first", "IP  ·  Acts second"]
        };
        for (i, name) in seats.into_iter().enumerate() {
            let height = 54. + extra * 0.23;
            let top = y + 68. + i as f32 * (height + 33.);
            label(ui, pos2(x, top), name, 14., TEXT);
            let text = &self.hands[i];
            if text.len() <= super::draft::TEXT_LIMIT && !text.trim().is_empty() {
                let count = text.split(',').count();
                right(
                    ui,
                    pos2(r.right(), top),
                    format!("{count} / {} hands", super::draft::MAX_HANDS),
                    13.,
                    MUTED,
                );
            }
            changed |= fields::named_input(
                ui,
                rect(x, top + 12., w, height),
                name,
                if linked {
                    ["BB hands, out of position", "Button hands, in position"][i]
                } else {
                    ["OOP hands", "IP hands"][i]
                },
                &mut self.hands[i],
                true,
            );
        }
        paragraph(
            ui,
            r.with_min_y(y + 230. + extra * 0.46),
            if linked {
                "Use weights for hands that reached this flop. Only postflop play is solved. Separate hands with commas. Add :0.5 for half weight or leave it off for full weight."
            } else {
                "Separate hands with commas, like QhQdJh3s:0.5, AsAh8c7c. Weights run from just above 0 to 1. For larger games, try 5 min and the local limit."
            },
            MUTED,
        );
        changed
    }

    fn betting(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let x = r.left();
        let w = r.width();
        let extra = (r.height() - 436.).clamp(0., 300.);
        let p = |y: f32| pos2(x, r.top() + y);
        heading(ui, p(16.), "Pot-limit sizes", 21., TEXT);
        let col = (w - 95.) / 3.;
        let y = r.top() + 55. + extra * 0.1;
        for (i, title) in ["OOP bet %", "IP bet %", "Raise %"].into_iter().enumerate() {
            label(ui, pos2(x + 95. + i as f32 * col, y), title, 14., TEXT);
        }
        let first = self.board().map_or(0, |c| c.len() - 3);
        let lesson = self.is_bet_menu();
        let mut changed = false;
        for (i, street) in STREETS.into_iter().enumerate() {
            let y = y + 32. + i as f32 * (43. + extra * 0.08);
            if lesson && i < 2 {
                if i == 0 {
                    let box_rect = rect(x, y - 18., w - 9., 78.);
                    ui.painter().rect_filled(box_rect, 9, WELL);
                    let question = "Which bet do aces prefer?";
                    let hint = "Try half pot and pot in the same game. Solve, then pick the aces and compare their bets with three kings.";
                    heading(ui, box_rect.min + vec2(12., 18.), question, 16., MINT);
                    paragraph(
                        ui,
                        box_rect.shrink(12.).with_min_y(box_rect.top() + 34.),
                        hint,
                        TEXT,
                    );
                    readout(ui, box_rect, "two bets", || format!("{question} {hint}"));
                }
                continue;
            }
            if first == 1 && i == 0 {
                // Use the unused flop row. The two shortcuts edit the same field as typing.
                label(ui, pos2(x, y), "Turn raise", 14., TEXT);
                for (j, (name, pct)) in [("No raise", "0"), ("One pot raise", "100")]
                    .into_iter()
                    .enumerate()
                {
                    let b = rect(x + 95. + j as f32 * 1.5 * col, y - 15., 1.5 * col - 9., 30.);
                    if button(ui, b, name, (self.sizes[1][2] == pct).then_some(BLUE)) {
                        self.sizes[1][2] = pct.into();
                        changed = true;
                    }
                }
                continue;
            }
            label(
                ui,
                pos2(x, y),
                format!("{street:?}"),
                15.,
                if i < first { MUTED } else { TEXT },
            );
            if i < first {
                label(
                    ui,
                    pos2(x + 95., y),
                    "Before the starting street",
                    14.,
                    MUTED,
                );
                continue;
            }
            for (j, size) in self.sizes[i].iter_mut().enumerate() {
                let row = rect(x + 95. + j as f32 * col, y - 17., col - 9., 34.);
                let action = [
                    "OOP bet, percent of pot",
                    "IP bet, percent of pot",
                    "raise, percent of pot after calling",
                ][j];
                changed |= fields::named_input(
                    ui,
                    row,
                    &format!("size{i}{j}"),
                    &format!("{street:?}, {action}"),
                    size,
                    false,
                );
            }
        }
        let help = if lesson {
            "OOP acts first. A check sends both hands to showdown. After either bet, IP can fold or call. Each of the 16 possible matchups has the same weight."
        } else {
            "Use 1–100% of pot or 0 for off. Try 25,50,100 for three bets. One raise per street with up to two sizes, like 50,100. Raises use the pot after calling. Chips round down and cap at all-in."
        };
        let area = r
            .with_min_y(y + 149. + extra * 0.16)
            .with_max_y(r.bottom() - 171. - extra * 0.25);
        paragraph(ui, area, help, MUTED);
        readout(ui, area, "sizing help", || help.into());
        let y = r.bottom() - 154. - extra * 0.25;
        heading(ui, pos2(x, y), "Solve limits", 18., TEXT);
        right(
            ui,
            pos2(r.right() - 158., y),
            self.training.summary(),
            14.,
            MINT,
        );
        readout(
            ui,
            rect(r.right() - 352., y - 14., 194., 28.),
            "editor method",
            || self.training.summary(),
        );
        if button(
            ui,
            rect(r.right() - 146., y - 16., 146., 32.),
            "Training method",
            None,
        ) {
            self.picker = Some(self.training);
        }
        let col = (w - 20.) / 3.;
        for (i, (title, value)) in [
            ("Max rounds", &mut self.rounds),
            ("Gap goal (%)", &mut self.target),
            ("Workers (1–2)", &mut self.threads),
        ]
        .into_iter()
        .enumerate()
        {
            let x = x + i as f32 * (col + 10.);
            label(ui, pos2(x, y + 34.), title, 14., TEXT);
            changed |=
                fields::named_input(ui, rect(x, y + 48., col, 34.), title, title, value, false);
        }
        let local = Spot::LOCAL_LIMIT;
        for (i, name) in ["48 MiB", local].into_iter().enumerate() {
            let b = if i == 0 {
                rect(r.right() - 183., y + 92., 71., 32.)
            } else {
                rect(r.right() - 106., y + 92., 106., 32.)
            };
            if button(ui, b, name, (self.local == (i == 1)).then_some(BLUE)) {
                self.local = i == 1;
                changed = true;
                ui.ctx().request_discard("Update the Omaha allowance");
            }
        }
        if first != 1 && self.work == Work::Turn {
            self.work = Work::Regular;
        }
        let offset = if w >= 510. {
            label(ui, pos2(x, y + 108.), "Work cap", 14., TEXT);
            72.
        } else {
            0.
        };
        let choices = [
            ("200M", Work::Regular),
            ("500M", Work::Turn),
            ("2B", Work::Full),
            ("5 min", Work::Timed),
        ];
        for (i, (name, option)) in choices
            .into_iter()
            .filter(|(_, option)| first == 1 || *option != Work::Turn)
            .enumerate()
        {
            let b = rect(x + offset + i as f32 * 63., y + 92., 57., 32.);
            if button(ui, b, name, (self.work == option).then_some(BLUE)) {
                self.work = option;
                changed = true;
                ui.ctx().request_discard("Update Omaha work allowance");
            }
        }
        let hint = if self.work == Work::Timed {
            "5 min of training. Preparation and the final check can add time."
        } else if self.local {
            "The local limit covers deals and training. Leave room for the app."
        } else {
            "Memory covers training. Deals can use another 32 MiB."
        };
        let bar = rect(x, y + 126., w, 26.);
        label(ui, bar.left_center(), hint, 13., MUTED);
        readout(ui, bar, "memory help", || hint.to_owned());
        changed
    }
}
