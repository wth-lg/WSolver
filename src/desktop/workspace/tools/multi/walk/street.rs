//! Look at the same decision over every compatible next card.
mod grid;
mod odds;
mod values;
use super::*;
use wsolver::three::physical::{CardBreakdown, HandFilter, StreetReport};

pub(super) fn name(visible: usize) -> &'static str {
    if visible == 3 {
        "Compare turns"
    } else {
        "Compare rivers"
    }
}

pub(super) enum Exit {
    Stay,
    Close,
    Deal(Card),
}

pub(super) struct Report {
    pub(super) before: Step,
    pub(super) dealt: Option<Card>,
    filter: Option<filter::Selection>,
    edit: Option<filter::Draft>,
    job: Option<Job<StreetReport>>,
    error: Option<String>,
    data: Option<Arc<StreetReport>>,
    moves: Vec<String>,
    ranking: Option<(compare::List, Option<CardBreakdown>)>,
    explanation: Option<odds::Page>,
    show_values: bool,
    seat: usize,
    action: usize,
    selected: Option<Card>,
}

impl Report {
    pub(super) fn new(
        ui: &Ui,
        result: &Arc<Solution>,
        step: &Step,
        budget: usize,
        selected: Option<Card>,
    ) -> Self {
        let mut report = Self::base(result, step, selected);
        report.refresh(ui, result, budget);
        report
    }

    pub(super) fn suits(result: &Arc<Solution>, step: &Step, data: Arc<StreetReport>) -> Self {
        let mut report = Self::base(result, step, None);
        report.data = Some(data);
        report.ranking = Some((compare::List::suits(), None));
        report
    }

    fn base(result: &Arc<Solution>, step: &Step, selected: Option<Card>) -> Self {
        let (id, mut board) = (step.id, step.board.clone());
        let node = result.profile.game().tree().node(id).unwrap();
        let dealt = if node.board_len() == board.len() {
            board.pop()
        } else {
            None
        };
        let before = Step {
            id,
            board,
            label: step.label.clone(),
        };
        let moves = node
            .choices()
            .map(|(a, c)| decision::name(a, node, c))
            .collect::<Vec<_>>();
        let action = usize::from(moves.len() > 1);
        Self {
            before,
            dealt,
            filter: None,
            edit: None,
            job: None,
            error: None,
            data: None,
            moves,
            ranking: None,
            explanation: None,
            show_values: false,
            seat: node.actor().unwrap(),
            action,
            selected: dealt.or(selected),
        }
    }

    fn refresh(&mut self, ui: &Ui, result: &Arc<Solution>, budget: usize) {
        self.error = None;
        self.data = None;
        let (id, board) = (self.before.id, self.before.board.clone());
        let solved = Arc::clone(result);
        let observed = self.filter.clone();
        let prices = self.show_values;
        match Job::start(ui.ctx().clone(), move |cancel, _| {
            let filter = observed.as_ref().map(|f| HandFilter {
                seat: f.draft.seat,
                hands: &f.hands,
            });
            if prices {
                solved
                    .profile
                    .priced_actions(id, &board, filter, solved.workers, budget, cancel)
            } else {
                solved
                    .profile
                    .filtered_actions(id, &board, filter, solved.workers, budget, cancel)
            }
        }) {
            Ok(j) => self.job = Some(j),
            Err(e) => self.error = Some(e),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        result: &Arc<Solution>,
        budget: usize,
        history: &[Step],
    ) -> Exit {
        if let Some((list, values)) = &mut self.ranking {
            let scope = self
                .filter
                .as_ref()
                .map_or_else(|| "All hands".into(), filter::Selection::label);
            let source = if let Some(values) = values {
                compare::Display::Net(values, self.seat)
            } else {
                compare::Display::Action(
                    self.data.as_ref().unwrap(),
                    self.action,
                    &self.moves[self.action],
                )
            };
            let target = match list.table(ui, r, &self.before.board, source, &scope) {
                compare::Pick::Stay => return Exit::Stay,
                compare::Pick::Back => ui.make_persistent_id("Sort cards"),
                compare::Pick::Card(card) => {
                    self.selected = Some(card);
                    ui.make_persistent_id(("strategy card", card))
                }
            };
            self.ranking = None;
            ui.memory_mut(|m| m.request_focus(target));
            ui.ctx().request_discard("Return to the selected card");
            return Exit::Stay;
        }
        if let Some(page) = &mut self.explanation {
            if page.show(ui, r) {
                self.explanation = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Explain odds")));
                ui.ctx().request_discard("Return to the same card");
            }
            return Exit::Stay;
        }
        if let Some(draft) = &mut self.edit {
            let cards = result.profile.game().cards();
            if let Some(exit) = draft.show(ui, r, &self.before, cards, self.filter.is_some(), false)
            {
                self.edit = None;
                match exit {
                    filter::Exit::Cancel => {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Filter hands")))
                    }
                    choice => {
                        self.filter = if let filter::Exit::Apply(f) = choice {
                            Some(f)
                        } else {
                            None
                        };
                        self.refresh(ui, result, budget);
                    }
                }
                ui.ctx().request_discard("Return to the card comparison");
            }
            return Exit::Stay;
        }
        let step = &self.before;
        let back = if self.dealt.is_some() {
            "Back to hand"
        } else {
            "Back to deck"
        };
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back)));
            match done {
                Ok(data) => {
                    if !data.rows.iter().any(|row| Some(row.card) == self.selected) {
                        self.selected = data
                            .rows
                            .iter()
                            .filter(|v| v.rates.is_some())
                            .max_by(|a, b| {
                                let p = |row: &wsolver::three::physical::StreetCard| {
                                    row.rates.as_ref().unwrap()[self.action]
                                };
                                p(a).total_cmp(&p(b))
                            })
                            .or_else(|| data.rows.first())
                            .map(|v| v.card);
                    }
                    self.data = Some(Arc::new(data))
                }
                Err(e) => self.error = Some(e),
            }
        }
        panel(ui, r);
        let r = r.shrink(20.);
        let x = r.left();
        let y = r.top();
        let title = if step.board.len() == 3 {
            "Turn strategy"
        } else {
            "River strategy"
        };
        heading(ui, pos2(x, y + 18.), title, 24., TEXT);
        for (i, &c) in step.board.iter().enumerate() {
            card(
                ui,
                rect(
                    r.center().x + 44. * (i as f32 - step.board.len() as f32 / 2.),
                    y,
                    39.,
                    54.,
                ),
                c,
            );
        }
        if button(ui, rect(r.right() - 140., y + 2., 140., 39.), back, None) {
            if let Some(job) = &self.job {
                job.stop();
            }
            return Exit::Close;
        }
        let toggle = rect(x + 197., y + 2., 139., 39.);
        if let Some(job) = &self.job {
            if self.show_values && button(ui, toggle, "Stop pricing", None) {
                job.stop();
            }
        } else if (self.show_values || self.data.as_ref().is_some_and(|r| r.rates.is_some()))
            && button(
                ui,
                toggle,
                if self.show_values {
                    "Show actions"
                } else {
                    "Show values"
                },
                Some(BLUE),
            )
        {
            self.show_values = !self.show_values;
            if !self
                .data
                .as_ref()
                .is_some_and(|r| !self.show_values || r.net.is_some())
            {
                self.refresh(ui, result, budget);
            }
            ui.ctx()
                .request_discard("Switch between actions and net values");
            return Exit::Stay;
        }
        if self.job.is_none()
            && button(
                ui,
                rect(r.right() - 281., y + 2., 133., 39.),
                "Filter hands",
                self.filter.as_ref().map(|_| GOLD),
            )
        {
            self.edit = Some(self.filter.as_ref().map_or_else(
                || filter::Draft {
                    seat: self.data.as_ref().map_or(0, |d| d.seat),
                    ..Default::default()
                },
                |f| f.draft.clone(),
            ));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Hands to observe")));
            ui.ctx().request_discard("Choose private cards to observe");
            return Exit::Stay;
        }
        if let Some(f) = &self.filter {
            let text = f.label();
            right(ui, pos2(r.right(), y + 55.), &text, 14., GOLD);
            readout(
                ui,
                rect(r.right() - 313., y + 42., 313., 26.),
                "street filter",
                || format!("Filtered hands. {text}"),
            );
        }
        let Some(data) = &self.data else {
            let text = self.error.as_deref().unwrap_or(if self.show_values {
                "Following the remaining bets and cards on each board…"
            } else {
                "Checking each card… Go back to stop."
            });
            paragraph(ui, rect(x, y + 92., r.width(), 84.), text, MUTED);
            readout(ui, r, "collecting cards", || text.to_string());
            return Exit::Stay;
        };
        if data.rows.is_empty() {
            let info =
                "No deal fits these hands and this board. Try a different hand or show all hands.";
            paragraph(ui, rect(x, y + 92., r.width(), 84.), info, MUTED);
            readout(ui, r, "no cards", || info.to_owned());
            return Exit::Stay;
        }
        if data.rates.is_some()
            && button(
                ui,
                rect(r.right() - 380., y + 2., 91., 39.),
                "Sort cards",
                None,
            )
        {
            self.ranking = Some((
                compare::List::default(),
                if self.show_values {
                    data.prices()
                } else {
                    None
                },
            ));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to grid")));
            ui.ctx()
                .request_discard("Sort cards or group them by rank or suit");
            return Exit::Stay;
        }
        let subtitle = format!(
            "Seat {} to act  ·  {} possible cards",
            data.seat + 1,
            data.rows.len()
        );
        label(ui, pos2(x, y + 48.), &subtitle, 15., MUTED);
        readout(ui, rect(x, y, r.width() - 180., 60.), "street", || {
            format!("{title}. {subtitle}. Board {}", card_names(&step.board))
        });
        let tabs = rect(x, y + 70., r.width(), 40.);
        let note = if self.show_values && data.net.is_some() {
            values::headline(ui, tabs, data, &mut self.seat)
        } else {
            moves(ui, tabs, &self.moves, &mut self.action, data);
            let action = &self.moves[self.action];
            let avg = grid::rate(data.rates.as_ref().map(|v| v[self.action]));
            if data.rates.is_some() {
                format!(
                    "Seat {}  ·  {action}   {avg} on average. Brighter tiles mean this move is more frequent.",
                    data.seat + 1
                )
            } else {
                "This line is never played. You can still deal a card to inspect the next decision."
                    .into()
            }
        };
        let action = &self.moves[self.action];
        let pricing = self.show_values && data.net.is_some();
        let metric = if pricing {
            grid::Metric::Values(values::Scale::new(data, self.seat))
        } else {
            grid::Metric::Action(self.action, action)
        };
        let card_row = data.rows.iter().find(|v| Some(v.card) == self.selected);
        let rare = card_row.is_some_and(|c| odds::rare(data, c));
        let note = if rare {
            let what = if pricing {
                format!("Seat {} net from the start.", self.seat + 1)
            } else {
                format!(
                    "Seat {}  ·  {action}   {} on average.",
                    data.seat + 1,
                    grid::rate(data.rates.as_ref().map(|p| p[self.action]))
                )
            };
            format!("{what} Rare line. Small changes in play can shift these results.")
        } else {
            note
        };
        if let Some(row) = card_row
            && button(
                ui,
                rect(r.right() - 125., y + 114., 125., 34.),
                "Explain odds",
                None,
            )
        {
            self.explanation = Some(odds::Page::new(self, history, data, row));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to cards")));
            ui.ctx().request_discard("Explain the odds on this line");
            return Exit::Stay;
        }
        label(
            ui,
            pos2(x, y + 131.),
            &note,
            15.,
            if rare { GOLD } else { MUTED },
        );
        readout(
            ui,
            rect(x, y + 116., r.width() - 135., 30.),
            "average action",
            || note.clone(),
        );
        grid::show(
            ui,
            r.with_min_y(y + 154.).with_max_y(r.bottom() - 71.),
            data,
            metric,
            &mut self.selected,
        );
        if let Some(row) = data.rows.iter().find(|v| Some(v.card) == self.selected) {
            let (detail, line) = if pricing {
                (values::detail(row, self.seat), values::summary(row))
            } else {
                let p = grid::rate(row.rates.as_ref().map(|v| v[self.action]));
                let odds = grid::rate(row.probability);
                let detail = format!("{action}   {p}     ·     Card chance   {odds}");
                let line = format!(
                    "Before any bets   {}     ·     Chance of this line on this card   {}",
                    frequency(row.prior_probability),
                    frequency(row.reach)
                );
                (detail, line)
            };
            let bottom = r.bottom() - 26.;
            card(ui, rect(x, bottom - 26., 37., 52.), row.card);
            heading(ui, pos2(x + 52., bottom - 13.), &detail, 18., TEXT);
            label(ui, pos2(x + 52., bottom + 14.), &line, 14., MUTED);
            readout(
                ui,
                rect(x, bottom - 27., r.width() - 170., 54.),
                "strategy here",
                || format!("{}. {detail}. {line}", card_names(&[row.card])),
            );
            let choose = if self.dealt.is_some() {
                "Use this card"
            } else {
                "Deal this card"
            };
            if self.dealt != Some(row.card)
                && button(
                    ui,
                    rect(r.right() - 152., bottom - 20., 152., 40.),
                    choose,
                    Some(MINT),
                )
            {
                return Exit::Deal(row.card);
            }
        }
        Exit::Stay
    }
}

fn moves(ui: &Ui, r: Rect, names: &[String], action: &mut usize, data: &StreetReport) {
    let count = ((r.width() / 202.) as usize).max(1);
    let many = names.len() > count;
    let row = if many { r.shrink2(vec2(91., 0.)) } else { r };
    let count = if many {
        count.saturating_sub(1).max(1)
    } else {
        names.len()
    };
    if many {
        if *action >= count && button(ui, r.with_max_x(r.left() + 83.), "Earlier", None) {
            *action = (*action / count - 1) * count;
            ui.ctx().request_discard("Earlier moves");
        }
        let next = (*action / count + 1) * count;
        if next < names.len() && button(ui, r.with_min_x(r.right() - 83.), "Later", None) {
            *action = next;
            ui.ctx().request_discard("Later moves");
        }
    }
    let start = *action / count * count;
    let w = (row.width() + 6.) / count as f32;
    for (i, name) in names.iter().enumerate().skip(start).take(count) {
        let box_ = rect(
            row.left() + w * (i - start) as f32,
            row.top(),
            w - 6.,
            row.height(),
        );
        let text = format!(
            "{}   {}",
            name,
            grid::rate(data.rates.as_ref().map(|v| v[i]))
        );
        let response = hit(ui, box_, ("compare action", i));
        if response.clicked() {
            *action = i;
            ui.ctx().request_discard("Change the action on all cards");
        }
        let tint = nav_tab(ui, &response, &text, i == *action);
        ui.painter()
            .text(box_.center(), Align2::CENTER_CENTER, text, bold(15.), tint);
    }
}
