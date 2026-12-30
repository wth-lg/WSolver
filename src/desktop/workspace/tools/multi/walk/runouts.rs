//! Inspect the exact chance distribution on the current all-in line.
mod compare;
mod filter;
mod grid;
mod line;
use super::*;
use wsolver::three::physical::{CardBreakdown, CardPrice, HandFilter, RunoutReport};

pub(super) fn name(step: &Step) -> &'static str {
    if step.board.len() == 3 {
        "See turns"
    } else {
        "See rivers"
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Metric {
    #[default]
    Net,
    Change,
    Chance,
}

#[derive(Default)]
pub(super) struct Report {
    list: Option<compare::List>,
    line: Option<line::History>,
    edit: Option<filter::Draft>,
    filter: Option<filter::Selection>,
    job: Option<Job<RunoutReport>>,
    data: Option<RunoutReport>,
    view: Option<CardBreakdown>,
    turn: Option<CardPrice>,
    metric: Metric,
    seat: usize,
    selected: Option<Card>,
    error: Option<String>,
}

impl Report {
    pub(super) fn observed(
        ui: &Ui,
        result: &Arc<Solution>,
        step: &Step,
        budget: usize,
        hand: [Card; 2],
    ) -> Self {
        let [a, b] = hand;
        let range = format!("{}{}", card_name(a), card_name(b));
        let selection = filter::Selection {
            draft: filter::Draft { seat: 0, range },
            hands: Arc::from([hand]),
        };
        Self::start(ui, result, step, budget, Some(selection))
    }
    pub fn new(ui: &Ui, result: &Arc<Solution>, step: &Step, budget: usize) -> Self {
        Self::start(ui, result, step, budget, None)
    }
    fn start(
        ui: &Ui,
        result: &Arc<Solution>,
        step: &Step,
        budget: usize,
        filter: Option<filter::Selection>,
    ) -> Self {
        let mut report = Self {
            filter: filter.clone(),
            seat: filter.as_ref().map_or(0, |f| f.draft.seat),
            ..Self::default()
        };
        let (id, board) = (step.id, step.board.clone());
        let solved = Arc::clone(result);
        match Job::start(ui.ctx().clone(), move |cancel, _| {
            let selection = filter.as_ref().map(|f| HandFilter {
                seat: f.draft.seat,
                hands: &f.hands,
            });
            solved
                .profile
                .filtered_outcomes(id, &board, selection, solved.workers, budget, cancel)
        }) {
            Ok(job) => report.job = Some(job),
            Err(e) => report.error = Some(e),
        }

        report
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        result: &Arc<Solution>,
        history: &[Step],
        budget: usize,
        back_label: &'static str,
    ) -> bool {
        let step = history.last().unwrap();
        let game = result.profile.game();
        let all_in = table::all_in(game, game.tree().node(step.id).unwrap());
        if let (Some(page), Some(data)) = (&mut self.line, &self.data) {
            if page.show(ui, r, game, history, data, self.filter.as_ref()) {
                self.line = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("View line")));
                ui.ctx().request_discard("Return to the selected card");
            }
            return false;
        }
        if let Some(form) = &mut self.edit {
            let cards = result.profile.game().cards();
            if let Some(exit) = form.show(ui, r, step, cards, self.filter.is_some(), all_in) {
                match exit {
                    filter::Exit::Cancel => {
                        self.edit = None;
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Filter hands")));
                    }
                    filter::Exit::Clear => *self = Self::new(ui, result, step, budget),
                    filter::Exit::Apply(f) => {
                        *self = Self::start(ui, result, step, budget, Some(f))
                    }
                }
                ui.ctx().request_discard("Return to the all-in cards");
            }
            return false;
        }
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back_label)));
            match done.and_then(|r|{let view=r.next_cards(None)?;Ok((r,view))}){
                Ok((_,view)) if view.net.is_none()=>self.error=Some(if view.rows.is_empty(){"No compatible deal includes these hands."}else{"These hands never take this betting line. There are no conditional odds or prices."}.into()),
                Ok((data,view))=>{self.data=Some(data);self.view=Some(view);},
                Err(e)=>self.error=Some(e),
            }
        }
        if let (Some(list), Some(view)) = (&mut self.list, &self.view) {
            let mut board = step.board.clone();
            if let Some(t) = self.turn {
                board.push(t.card);
            }
            let scope = self
                .filter
                .as_ref()
                .map_or_else(|| "All hands".into(), filter::Selection::label);
            let target = match list.show(ui, r, &board, view, self.seat, &scope) {
                compare::Pick::Stay => return false,
                compare::Pick::Back => ui.make_persistent_id("Compare"),
                compare::Pick::Card(c) => {
                    self.selected = Some(c);
                    ui.make_persistent_id(("price card", c))
                }
            };
            self.list = None;
            ui.memory_mut(|m| m.request_focus(target));
            ui.ctx().request_discard("Return to the deck");
            return false;
        }
        panel(ui, r);
        let r = r.shrink(20.);
        let x = r.left();
        let y = r.top();
        let mut board = step.board.clone();
        if let Some(turn) = self.turn {
            board.push(turn.card);
        }
        let title = if board.len() == 3 {
            "Turn cards"
        } else {
            "River cards"
        };
        heading(ui, pos2(x, y + 19.), title, 25., TEXT);
        let back = rect(r.right() - 148., y + 3., 148., 39.);
        if button(ui, back, back_label, None) {
            return true;
        }
        if let Some(job) = &self.job {
            paragraph(
                ui,
                rect(x, y + 72., r.width(), 58.),
                "Pricing the remaining cards on this line…",
                MUTED,
            );
            if button(ui, rect(x, y + 145., 145., 39.), "Stop pricing", None) {
                job.stop();
            }
            return false;
        }
        if button(
            ui,
            rect(back.left() - 154., back.top(), 142., back.height()),
            "Filter hands",
            if self.filter.is_some() {
                Some(GOLD)
            } else {
                None
            },
        ) {
            self.edit = Some(self.filter.as_ref().map_or_else(
                || filter::Draft {
                    seat: self.seat,
                    ..Default::default()
                },
                |f| f.draft.clone(),
            ));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Hands to observe")));
            ui.ctx().request_discard("Select hands to observe");
            return false;
        }
        if let Some(f) = &self.filter {
            let note = f.label();
            right(ui, pos2(back.right(), y + 62.), &note, 14., GOLD);
            readout(
                ui,
                rect(back.left() - 160., y + 46., 308., 31.),
                "observer",
                || format!("Filtered hands. {note}"),
            );
        }
        let Some(view) = &self.view else {
            let error = self
                .error
                .as_deref()
                .unwrap_or("Could not price these cards.");
            paragraph(ui, rect(x, y + 72., r.width(), 68.), error, CORAL);
            readout(ui, r, "price error", || error.to_owned());
            if button(
                ui,
                rect(x, y + 145., 156., 39.),
                if self.filter.is_some() {
                    "Show all hands"
                } else {
                    "Retry pricing"
                },
                Some(MINT),
            ) {
                *self = Self::new(ui, result, step, budget);
            }
            return false;
        };
        if step.board.len() == 3 {
            let action = rect(r.right() - 145., r.bottom() - 59., 145., 43.);
            let label = if self.turn.is_some() {
                "Back to turns"
            } else {
                "See rivers"
            };
            let current = view.rows.iter().find(|v| Some(v.card) == self.selected);
            let can_visit = current.is_some_and(|r| r.value.net.is_some());
            if (can_visit || self.turn.is_some()) && button(ui, action, label, Some(MINT)) {
                let turn = if self.turn.is_some() {
                    None
                } else {
                    current.copied()
                };
                match self.data.as_ref().unwrap().next_cards(turn.map(|v| v.card)) {
                    Ok(next) => {
                        self.selected = self.turn.map(|c| c.card);
                        self.turn = turn;
                        self.view = Some(next);
                        let target = if turn.is_none() {
                            "See rivers"
                        } else {
                            "Back to turns"
                        };
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
                        ui.ctx().request_discard("Change street in the same line");
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.view = None;
                    }
                }
                return false;
            }
        }
        if button(
            ui,
            rect(x + 253., back.top(), 109., back.height()),
            "Compare",
            Some(BLUE),
        ) {
            self.list = Some(compare::List::default());
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to grid")));
            ui.ctx()
                .request_discard("Compare cards by value and likelihood");
            return false;
        }
        if button(
            ui,
            rect(x + 148., back.top(), 97., back.height()),
            "View line",
            None,
        ) {
            self.line = Some(line::History::default());
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to cards")));
            ui.ctx().request_discard("Review the betting history");
            return false;
        }
        let note = if let Some(turn) = self.turn {
            format!(
                "{} possible  ·  {}   {}",
                view.rows.len(),
                card_names(&[turn.card]),
                frequency(turn.value.probability.unwrap())
            )
        } else {
            format!(
                "{} possible  ·  {}",
                view.rows.len(),
                if all_in {
                    "After the all-in"
                } else {
                    "Betting complete"
                }
            )
        };
        label(ui, pos2(x, y + 51.), &note, 15., MUTED);
        for (i, &c) in board.iter().enumerate() {
            let offset = (i as f32 - (board.len() - 1) as f32 * 0.5) * 45.;
            card(
                ui,
                Rect::from_center_size(pos2(r.center().x + offset, y + 29.), vec2(39., 55.)),
                c,
            );
        }
        readout(
            ui,
            rect(x, y, r.width() - 310., 64.),
            "all-in cards",
            || format!("{title}. {note}. Board {}", card_names(&board)),
        );
        let seat_y = y + 83.;
        for i in 0..3 {
            let bounds = rect(x + i as f32 * 94., seat_y, 90., 38.);
            let label = format!("Seat {}", i + 1);
            let response = hit(ui, bounds, ("view seat", i));
            if response.clicked() {
                self.seat = i;
                ui.ctx().request_discard("View a different seat");
            }
            let color = nav_tab(ui, &response, &label, self.seat == i);
            ui.painter().text(
                bounds.center(),
                Align2::CENTER_CENTER,
                label,
                bold(15.),
                color,
            );
        }
        let baseline = view.net.map_or_else(
            || "No average".into(),
            |v| format!("Average   {} bb", net_bb(v[self.seat] / 100.)),
        );
        for (i, (metric, name)) in [
            (Metric::Net, "Net bb"),
            (Metric::Change, "Change"),
            (Metric::Chance, "Chance"),
        ]
        .into_iter()
        .enumerate()
        {
            let tab = rect(r.right() - (2 - i) as f32 * 94. - 90., seat_y, 90., 38.);
            let response = hit(ui, tab, ("card metric", i));
            if response.clicked() {
                self.metric = metric;
                ui.ctx().request_discard("Compare card values or odds");
            }
            let color = nav_tab(ui, &response, name, self.metric == metric);
            ui.painter()
                .text(tab.center(), Align2::CENTER_CENTER, name, bold(15.), color);
        }
        let hint = match self.metric {
            Metric::Chance => "Blue highlights the most likely cards",
            Metric::Change => "Change in bb from average",
            Metric::Net => "Green above average, red below",
        };
        heading(ui, pos2(x + 302., seat_y + 19.), &baseline, 16., TEXT);
        label(ui, pos2(x, y + 69.), hint, 13., MUTED);
        readout(
            ui,
            rect(x + 295., seat_y, r.width() - 590., 38.),
            "price basis",
            || format!("Seat {}. {baseline}. {hint}", self.seat + 1),
        );
        let area = r.with_min_y(seat_y + 53.).with_max_y(r.bottom() - 91.);
        grid::show(ui, area, view, self.seat, self.metric, &mut self.selected);
        if let Some(row) = view.rows.iter().find(|v| Some(v.card) == self.selected) {
            let bar = r.with_min_y(r.bottom() - 75.);
            detail(
                ui,
                if step.board.len() == 3 {
                    bar.with_max_x(r.right() - 158.)
                } else {
                    bar
                },
                row,
                self.seat,
                view.net,
            );
        }
        false
    }
}

fn detail(ui: &Ui, r: Rect, row: &CardPrice, seat: usize, avg: Option<[f64; 3]>) {
    let x = r.left();
    let y = r.top();
    ui.painter().rect_filled(r, 11, WELL);
    card(ui, rect(x + 14., y + 10., 39., 54.), row.card);
    let odds = row
        .value
        .probability
        .map_or_else(|| "No odds".into(), |p| format!("{} chance", frequency(p)));
    heading(ui, pos2(x + 69., y + 24.), &odds, 16., TEXT);
    let change = match (row.value.net, avg) {
        (Some(v), Some(avg)) => format!("{} bb vs average", net_bb((v[seat] - avg[seat]) / 100.)),
        _ => "No deals on this line".into(),
    };
    label(ui, pos2(x + 69., y + 51.), &change, 15., MUTED);
    let width = (r.width() - 308.) / 3.;
    let mut text = format!(
        "{}. {odds}. Seat {} {change}.",
        card_names(&[row.card]),
        seat + 1
    );
    for i in 0..3 {
        let left = x + 303. + width * i as f32;
        let name = format!("Seat {}", i + 1);
        let value = row
            .value
            .net
            .map_or_else(|| "—".into(), |v| format!("{} bb", net_bb(v[i] / 100.)));
        label(
            ui,
            pos2(left, y + 23.),
            &name,
            14.,
            if i == seat { MINT } else { MUTED },
        );
        heading(ui, pos2(left, y + 50.), &value, 17., TEXT);
        text += &format!(" {name} {value}.");
    }
    readout(ui, r, "selected outcome", || text.clone());
}
