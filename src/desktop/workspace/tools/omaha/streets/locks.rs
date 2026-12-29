mod cost;
mod hands;
mod lesson;
pub(super) use lesson::Lesson;
mod mix;
use chop_solver::cards::Card;
mod reply;
use super::{
    super::report::pct,
    Job, Solved, Spot, announce, cards, decimal,
    view::{Policy, SEAT, Values, line_text, move_name, shortcut, signed},
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{sync::atomic::Ordering, time::Duration};
use wsolver::{
    equity::omaha::postflop::{
        Lock,
        navigation::{Holding, Position, Step},
    },
    pot_limit::Action,
};

pub(super) const LOCK: &str = "Lock hand";

pub(super) struct Sheet {
    seat: usize,
    board: Vec<Card>,
    actions: Vec<Action>,
    hands: hands::Hands,
    example: Option<lesson::Example>,
    history: String,
    line: Vec<Step>,
    reply: Option<Result<reply::Reply, String>>,
    following: bool,
    names: Vec<String>,
    prizes: bool,
    selected: Option<usize>,
    editor: Option<mix::Editor>,
    job: Option<Job<Solved>>,
    result: Option<Solved>,
    error: Option<String>,
}

fn returns(policy: Policy<'_>) -> [f64; 2] {
    match policy {
        Policy::Chips(x) => x.solution().report.seats.each_ref().map(|s| s.ev),
        Policy::Prizes(x) => x.solution().report.seats.each_ref().map(|s| s.change),
    }
}

impl Sheet {
    pub fn new<M: Values, N>(
        line: &[Step],
        seat: usize,
        actions: &[(Action, f64)],
        range: &[Holding<'_, M>],
        selected: usize,
        pos: &Position<'_, N>,
    ) -> Self {
        Self {
            seat,
            line: line.to_vec(),
            reply: None,
            following: false,
            board: pos.board.to_vec(),
            actions: actions.iter().map(|a| a.0).collect(),
            hands: hands::Hands::new(range, selected),
            example: None,
            history: if line.is_empty() {
                "First action".into()
            } else {
                line_text(line)
            },
            names: actions
                .iter()
                .map(|&(a, _)| move_name(a, seat, pos))
                .collect(),
            prizes: M::PRIZES,
            selected: None,
            editor: None,
            job: None,
            result: None,
            error: None,
        }
    }

    fn solve(&mut self, ui: &Ui, source: &Spot, weights: &[f64]) {
        self.hands.rows[self.hands.at].fixed = (!weights.is_empty()).then(|| weights.to_vec());
        if let Some(i) = weights.iter().rposition(|&p| p > 0.) {
            self.selected = Some(i);
        }
        self.result = None;
        self.reply = None;
        self.following = false;
        self.error = None;
        let locks: Vec<_> = self
            .hands
            .rows
            .iter()
            .filter_map(|h| {
                let weights = h.fixed.as_ref()?;
                Some(Lock {
                    line: self
                        .line
                        .iter()
                        .filter_map(|&s| match s {
                            Step::Play(i, a) => Some((i, a)),
                            Step::Deal(_) => None,
                        })
                        .collect(),
                    board: self.board.clone(),
                    hand: h.cards,
                    strategy: self
                        .actions
                        .iter()
                        .copied()
                        .zip(weights.iter().copied())
                        .collect(),
                })
            })
            .collect();
        if locks.is_empty() {
            self.selected = None;
            ui.ctx().request_discard("Clear the last Omaha lock");
            return;
        }
        let spot = source.clone();
        match Job::spawn(ui.ctx().clone(), move |cancel| {
            spot.solve_locked(&locks, cancel, &Default::default())
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
        ui.ctx().request_discard("Try this Omaha lock");
    }

    fn choices(&mut self, ui: &Ui, r: Rect, source: &Spot) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "Lock hands", 22., TEXT);
        let count = self.hands.count();
        let chooser = format!("Hands  ·  {count} fixed  ›");
        if std::mem::take(&mut self.hands.restore) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(&chooser)));
        }
        if button(
            ui,
            rect(r.right() - 198., y - 4., 198., 32.),
            &chooser,
            None,
        ) || super::view::shortcut(ui, Key::H)
        {
            self.hands.open();
            ui.ctx().request_discard("Choose another Omaha hand");
        }
        let unit = if self.prizes {
            "Prize game"
        } else {
            "Chip game"
        };
        let holding = format!("{}  ·  {unit}", SEAT[self.seat]);
        let cards_x = x + r.width() * 0.47;
        let current = &self.hands.rows[self.hands.at];
        let w = ((r.width() - 70.) / 9.).min(36.);
        for (start, name, c) in [
            (x, holding.as_str(), &current.cards[..]),
            (cards_x, "Board", &self.board[..]),
        ] {
            label(ui, pos2(start, y + 50.), name, 14., MUTED);
            cards(ui, pos2(start, y + 64.), w, c, &[]);
        }
        let line = rect(x, y + 125., r.width(), 42.);
        let mut last = self.history.as_str();
        let mut short = last.to_owned();
        while ui
            .painter()
            .layout(short.clone(), FontId::proportional(14.), TEXT, line.width())
            .size()
            .y
            > line.height()
        {
            let Some((_, tail)) = last.split_once(" · ") else {
                break;
            };
            last = tail;
            short = format!("… {tail}");
        }
        paragraph(ui, line, short, TEXT);
        readout(ui, r.with_max_y(line.bottom()), "Lock position", || {
            format!(
                "Lock hands. {count} fixed. {unit}. {} holds {}. Board {}. {}.",
                SEAT[self.seat],
                card_names(&current.cards),
                card_names(&self.board),
                self.history
            )
        });
        label(ui, pos2(x, y + 184.), "Always play", 14., MUTED);
        let old = x + r.width() * 0.73;
        right(ui, pos2(old, y + 184.), "Original", 14., MUTED);
        right(ui, pos2(r.right() - 13., y + 184.), "Locked", 14., MUTED);
        for (i, name) in self.names.iter().enumerate() {
            let at = rect(x, y + 201. + i as f32 * 48., r.width(), 41.);
            let freq = current
                .original
                .as_ref()
                .map_or_else(|| "No reach".into(), |m| pct(m[i]));
            let weight = current.fixed.as_ref().map_or(0., |m| m[i]);
            let active = weight == 1.;
            let fixed = if current.fixed.is_none() {
                "—".into()
            } else if active {
                "100%".into()
            } else if weight == 0. {
                "0%".into()
            } else {
                pct(weight)
            };
            let response = hit(ui, at, ("Always", i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    response.enabled(),
                    active,
                    format!("Always {name}"),
                )
            });
            ui.ctx().accesskit_node_builder(response.id, |n| {
                n.set_description(format!(
                    "Original frequency {freq}. Locked {fixed}. Solve with this action fixed."
                ))
            });
            let color = if weight > 0. { MINT } else { TEXT };
            ui.painter()
                .rect_filled(at, 9, if active { rgb(23, 57, 61) } else { WELL });
            outline(
                ui,
                at,
                9,
                if response.has_focus() || response.hovered() {
                    TEXT
                } else if active {
                    MINT
                } else {
                    LINE
                },
            );
            label(ui, at.left_center() + vec2(13., 0.), name, 15., color);
            right(ui, pos2(old, at.center().y), freq, 15., MUTED);
            right(ui, at.right_center() - vec2(13., 0.), fixed, 15., color);
            if response.clicked() && !super::practice::repeated(ui) {
                let mut pure = vec![0.; self.names.len()];
                pure[i] = 1.;
                self.solve(ui, source, &pure);
                return;
            }
        }
        let at = rect(x, y + 206. + self.names.len() as f32 * 48., r.width(), 35.);
        let edit = at.with_max_x(x + 145.);
        if current.fixed.is_some()
            && button(
                ui,
                rect(x + 151., at.top(), 81., at.height()),
                "Unlock",
                None,
            )
        {
            self.solve(ui, source, &[]);
            return;
        }
        if button(ui, edit, "Set percentages", None) && !super::practice::repeated(ui) {
            let n = self.names.len();
            let weights = current
                .fixed
                .as_ref()
                .or(current.original.as_ref())
                .cloned()
                .unwrap_or_else(|| vec![1. / n as f64; n]);
            self.editor = Some(mix::Editor::new(&weights));
            ui.ctx().request_discard("Edit Omaha percentages");
        }
        if let Some(selected) = self.selected
            && self.result.is_some()
        {
            let caption = format!("After {}  ›", self.names[selected]);
            let b = button_response(ui, at.with_min_x(x + 238.), &caption, Some(BLUE));
            b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), &caption));
            Popup::menu(&b)
                .frame(Frame::popup(ui.style()).fill(PANEL).inner_margin(8))
                .show(|ui| {
                    ui.set_width(218.);
                    for i in 0..self.names.len() {
                        let (_, a) = ui.allocate_space(vec2(218., 32.));
                        if button(
                            ui,
                            a,
                            &format!("After {}", self.names[i]),
                            (i == selected).then_some(MINT),
                        ) {
                            self.selected = Some(i);
                            self.reply = None;
                            ui.close();
                            ui.ctx().request_discard("Follow a different Omaha move");
                        }
                    }
                });
        }
        if let Some(example) = self.example {
            example.controls(self, ui, r, source);
            return;
        }
        let hint = if self.result.is_some() && current.fixed.is_none() {
            "This hand can still adjust. Select a move to lock it too. Open Hands to review active locks."
        } else if self.result.is_some() {
            "Choose the move to follow. Even at 0% for this hand, other hands could play it."
        } else {
            "Choose a move or set percentages. Open Hands to give other hands their own settings."
        };
        let area = r.with_min_y(r.bottom() - 56.);
        paragraph(ui, area, hint, MUTED);
        readout(ui, area, "Lock help", || hint.to_owned());
    }

    fn effect(&self, ui: &Ui, r: Rect, spot: &Spot, game: &Solved) {
        let first = game.policy(!self.prizes);
        let changed = self.result.as_ref().map(|g| g.policy(!self.prizes));
        let before = returns(first);
        let after = changed.map(returns);
        let cost = changed.and_then(|locked| cost::estimate(spot, self.seat, first, locked));
        let unclear = !self.prizes && cost.as_ref().is_none_or(|c| !c.distinct());
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "From the start", 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 12.),
            spot.training.summary(),
            14.,
            MUTED,
        );
        let units = if self.prizes {
            "Average prize change across all starting hands"
        } else {
            "Average net chips across all starting hands"
        };
        label(ui, pos2(x, y + 46.), units, 14., MUTED);
        let columns = [x + r.width() * 0.45, x + r.width() * 0.72, r.right()];
        for (end, name) in columns.into_iter().zip(["Original", "Locked", "Change"]) {
            right(ui, pos2(end, y + 86.), name, 14., MUTED);
        }
        for (i, seat) in SEAT.into_iter().enumerate() {
            let at = rect(x, y + 105. + 50. * i as f32, r.width(), 43.);
            if i == self.seat {
                ui.painter().rect_filled(at, 8, WELL);
            }
            let cy = at.center().y;
            heading(ui, pos2(x + 9., cy), seat, 16., TEXT);
            let numbers = [
                decimal(before[i], 5),
                after.map_or_else(|| "—".into(), |a| decimal(a[i], 5)),
                after.map_or_else(|| "—".into(), |a| signed(a[i] - before[i])),
            ];
            for (j, value) in numbers.iter().enumerate() {
                right(
                    ui,
                    pos2(columns[j], cy),
                    value,
                    15.,
                    match after {
                        Some(a) if j == 2 && (unclear || (a[i] - before[i]).abs() < 1e-5) => MUTED,
                        Some(a) if j == 2 && a[i] < before[i] => CORAL,
                        Some(_) if j == 2 => MINT,
                        _ => TEXT,
                    },
                );
            }
            readout(ui, at, ("Lock returns", i), || {
                format!(
                    "{seat}. {units}. Original {}. Locked {}. Change {}.",
                    numbers[0], numbers[1], numbers[2]
                )
            });
        }
        for (i, (name, policy)) in [("Original", Some(first)), ("Locked", changed)]
            .into_iter()
            .enumerate()
        {
            let Some(policy) = policy else {
                continue;
            };
            let m = policy.measure(spot);
            let area = rect(x, y + 227. + 72. * i as f32, r.width(), 65.);
            let detail = format!("{}  ·  {} rounds", m.status, m.rounds);
            label(ui, area.min + vec2(0., 8.), name, 14., TEXT);
            right(ui, area.right_top() + vec2(0., 8.), &detail, 14., m.color);
            label(ui, area.min + vec2(0., 29.), &m.score, 14., MUTED);
            let gains = format!(
                "Gains in {}   OOP {}   IP {}",
                m.unit,
                decimal(m.gains[0], 6),
                decimal(m.gains[1], 6)
            );
            label(ui, area.min + vec2(0., 49.), &gains, 13., MUTED);
            readout(ui, area, ("Lock score", i), || {
                format!("{name}. {detail}. {}. {gains}.", m.score)
            });
        }
        let area = r.with_min_y(r.bottom() - 113.).with_max_y(r.bottom() - 51.);
        let reason = self.reply.as_ref().and_then(|reply| reply.as_ref().err());
        if let Some(range) = cost {
            range.show(ui, area, reason.map(String::as_str));
            return;
        }
        let (tip, color) = if let Some(e) = &self.error {
            (e.as_str(), CORAL)
        } else if let Some(Err(reason)) = &self.reply {
            (reason.as_str(), MUTED)
        } else if after.is_some() {
            (
                "Locked gains allow both players to adjust everywhere else. Tiny changes can come from stopping the solver early.",
                MUTED,
            )
        } else if self.job.is_some() {
            ("Re-solving from the start with the current locks…", GOLD)
        } else {
            (
                "Choose a move on the left to see how much each player gains or loses across the whole game.",
                MUTED,
            )
        };

        paragraph(ui, area, tip, color);
        announce(ui, area, || tip.to_owned());
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, spot: &Spot, game: &Solved) -> bool {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            if self
                .job
                .take()
                .is_some_and(|j| j.cancel.load(Ordering::Relaxed))
            {
                return false;
            }
            match result {
                Ok(solve) => self.result = Some(solve),
                Err(e) => self.error = Some(e),
            }
        }
        if self.hands.dialog(ui.ctx(), &self.names) {
            if self.hands.restore {
                return true;
            }
            ui.disable();
        }
        if let Some(editor) = &mut self.editor {
            if let Some(action) = editor.show(ui.ctx(), &self.names) {
                self.editor = None;
                match action {
                    mix::Change::Cancel => {}
                    mix::Change::Apply(mix) => self.solve(ui, spot, &mix),
                }
                ui.ctx().request_discard("Close Omaha percentages");
                return true;
            }
            ui.disable();
        }
        let left = body.with_max_x(body.left() + body.width() * 0.46);
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let r = right.shrink(20.);
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            self.choices(ui, left.shrink(20.), spot)
        });
        if self.reply.is_none()
            && let (Some(i), Some(solve)) = (self.selected, self.result.as_ref())
        {
            let mut line = self.line.clone();
            line.push(Step::Play(self.seat, self.actions[i]));
            let policies = [game, solve].map(|g| g.policy(!self.prizes));
            let provisional = policies.iter().any(|p| match p {
                Policy::Chips(x) => x.solution().stopped != super::Stop::Target,
                Policy::Prizes(x) => x.solution().stopped != super::Stop::Target,
            });
            self.reply = Some(reply::Reply::new(
                &line,
                policies,
                provisional,
                self.names[i].clone(),
            ));
        }
        if self.reply.as_ref().is_some_and(Result::is_err) {
            self.following = false;
        }
        let mut footer = r.with_min_y(r.bottom() - 40.);
        let odds = self
            .example
            .filter(|_| self.selected == Some(1))
            .and_then(|e| e.odds(self));
        if self.following
            && let Some(Ok(reply)) = &mut self.reply
        {
            reply.show(ui, r, odds);
            if button(ui, footer, "Back to totals", None) || shortcut(ui, Key::Escape) {
                self.following = false;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Follow move")));
                ui.ctx().request_discard("Return to locked results");
            }
            return true;
        }
        self.effect(ui, r, spot, game);
        if matches!(self.reply, Some(Ok(_))) {
            let follow = footer.with_min_x(footer.center().x + 6.);
            footer = footer.with_max_x(footer.center().x - 6.);
            if button(ui, follow, "Follow move", Some(MINT)) && !super::practice::repeated(ui) {
                self.following = true;
                ui.ctx().request_discard("Look at the reply");
            }
        }
        if let Some(job) = &self.job {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
            if job.cancel.load(Ordering::Relaxed) {
                label(ui, footer.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, footer, "Stop solve", None) || shortcut(ui, Key::Escape) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        } else if button(ui, footer, "Back to hand", None) || shortcut(ui, Key::Escape) {
            return false;
        }
        true
    }
}
