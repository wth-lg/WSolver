//! One public history. Each player has an independent example.
mod practice;
mod prices;
mod report;
mod river;
mod table;
use super::{Arc, Decision, FULL, ResultView, Screen, Solution, ThreadPoolBuilder, bb, hands, key};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use wsolver::table::{Action, streets::Node};

struct Step {
    id: usize,
    river: Option<u8>,
    event: String,
    prices: Option<(Arc<Decision>, [u8; 2])>,
}
impl Step {
    fn board(&self, base: [u8; 4]) -> Vec<u8> {
        base.into_iter().chain(self.river).collect()
    }
}

pub(super) struct Walk {
    solution: Arc<Solution>,
    board: [u8; 4],
    path: Vec<Step>,
    pending: Screen<Step>,
    grid: Option<Box<hands::GridView>>,
    estimate: Option<bool>,
    drill: Option<practice::Drill>,
    picker: Option<river::Picker>,
    report: Option<Screen<report::Cards>>,
}

impl Drop for Walk {
    fn drop(&mut self) {
        self.pending.stop();
        if let Some(job) = &self.report {
            job.stop()
        }
    }
}
fn id([a, b]: [u8; 2]) -> u16 {
    combo_index(a, b) as u16
}

fn wager(node: Node<'_>) -> u32 {
    let s = node.actor().unwrap();
    node.choices().nth(1).unwrap().1.committed()[s] - node.committed()[s]
}

fn verb(action: Action, chips: u32) -> String {
    match action {
        Action::Check => "Check".into(),
        Action::Fold => "Fold".into(),
        Action::Call => format!("Call {} bb", bb(chips)),
        Action::RaiseTo(_) => format!("Bet {} bb", bb(chips)),
    }
}

impl Walk {
    pub(super) fn new(v: &ResultView) -> Self {
        let root = Step {
            id: 0,
            river: None,
            event: String::new(),
            prices: Some((v.both.start.clone(), v.spot.pair)),
        };
        Self {
            solution: v.both.solved.clone(),
            board: v.spot.board,
            path: vec![root],
            pending: Screen::First,
            grid: None,
            estimate: None,
            drill: None,
            picker: None,
            report: None,
        }
    }
    fn go(&mut self, step: Step) {
        let sol = self.solution.clone();
        let plan = sol.plan();
        let node = plan.tree().node(step.id).unwrap();
        let Some(side) = node
            .actor()
            .filter(|_| node.board_len() == 4 || step.river.is_some())
        else {
            self.path.push(step);
            return;
        };
        let seat = plan.runouts().chance().seats()[side];
        let last = self.path.iter().rev().find_map(|p| {
            let (d, pair) = p.prices.as_ref()?;
            (d.seat == seat).then_some(*pair)
        });
        self.pending = Screen::launch(move |stop| {
            let pool = ThreadPoolBuilder::new()
                .num_threads(8)
                .build()
                .map_err(|_| "Could not start the review workers.")?;
            let d = sol
                .inspect(step.id, step.river, &pool, stop)?
                .ok_or("Stopped.")?;
            let Some(fallback) = d.hands.iter().max_by(|a, b| a.reach.total_cmp(&b.reach)) else {
                return Err("No pair has an opposing range here. Try another line.".to_owned());
            };
            let pair = last
                .filter(|&pair| d.hand(id(pair)).is_some())
                .unwrap_or_else(|| hands::cards(fallback.combo));
            Ok(Step {
                prices: Some((Arc::new(d), pair)),
                ..step
            })
        });
    }
    fn river(&mut self, card: u8) {
        let event = format!("River   ·   {}", card_names(&[card]));
        let id = self.path.last().unwrap().id;
        self.go(Step {
            id,
            river: Some(card),
            event,
            prices: None,
        });
    }
    fn follow(&mut self, index: usize) {
        let current = self.path.last().unwrap();
        let plan = self.solution.plan();
        let node = plan.tree().node(current.id).unwrap();
        let seat = plan.runouts().chance().seats()[node.actor().unwrap()];
        let (action, child) = node.choices().nth(index).unwrap();
        let event = format!("{}   ·   {}", FULL[seat], verb(action, wager(node)));
        self.go(Step {
            id: child.index(),
            river: current.river,
            event,
            prices: None,
        })
    }

    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect) -> bool {
        if self.pending.running(
            ui,
            row,
            area,
            "Following the hand",
            "Reading the next player’s choices",
        ) {
            return false;
        }
        if let Screen::Error(message) = &self.pending {
            panel(ui, area);
            paragraph(ui, area.shrink(24.), message, MUTED);
            readout(ui, area, "unavailable line", || message.clone());
            if button(
                ui,
                row.with_min_x(row.right() - 172.),
                "Back one step",
                None,
            ) || key(ui, Key::Escape)
            {
                self.pending = Screen::First;
                ui.ctx().request_discard("Keep the previous decision");
            }
            return false;
        }
        if let Screen::Ready(next) = std::mem::take(&mut self.pending) {
            self.path.push(*next)
        }
        let here = self.path.last_mut().unwrap();
        let board = here.board(self.board);
        if let Some(job) = &mut self.report {
            if job.running(
                ui,
                row,
                area,
                "River report",
                "Comparing the remaining cards",
            ) {
                return false;
            }
            let next = match job {
                Screen::Ready(cards) => cards.show(ui, row, area, self.board),
                Screen::Error(e) => {
                    panel(ui, area);
                    paragraph(ui, area.shrink(28.), &*e, TEXT);
                    readout(ui, area, "report issue", || e.clone());
                    (button(ui, row.with_min_x(row.right() - 154.), "Back to turn", None)
                        || key(ui, Key::Escape))
                    .then_some(None)
                }
                _ => None,
            };
            if let Some(choice) = next {
                self.report = None;
                if let Some(card) = choice {
                    self.river(card);
                }
                ui.ctx().request_discard("Leave the river report");
            }
            return false;
        }
        if let Some(picker) = &mut self.picker {
            if let Some(choice) = picker.show(ui, row, area, self.board) {
                self.picker = None;
                if let Some(card) = choice {
                    self.river(card);
                }
                ui.ctx().request_discard("Review a river");
            }
            return false;
        }
        if let Some(grid) = &mut self.grid {
            let (d, pair) = here.prices.as_mut().unwrap();
            if let Some(next) = grid.show(ui, row, area, &board, d) {
                if let Some(next) = next {
                    *pair = next
                }
                self.grid = None;
                ui.ctx()
                    .request_discard("Change only this player’s example");
            }
            return false;
        }
        if let Some(drill) = &mut self.drill {
            let d = &self.path.last().unwrap().prices.as_ref().unwrap().0;
            if drill.show(ui, [row, area], &self.solution, d, &board, &self.path) {
                self.drill = None;
                ui.ctx().request_discard("Restore the same decision");
            }
            return false;
        }
        if let Some((d, _)) = &here.prices
            && d.reach > 0.
            && (button(
                ui,
                rect(row.right() - 740., row.top(), 136., row.height()),
                "Practice here",
                Some(MINT),
            ) || key(ui, Key::P))
        {
            self.drill = Some(practice::Drill::new(d, 0));
            ui.ctx().request_discard("Practise this decision");
            return false;
        }
        if let Some(now) = &mut self.estimate {
            let (d, pair) = here.prices.as_ref().unwrap();
            if prices::show(
                ui,
                [row, area],
                &self.solution,
                d,
                *pair,
                &board,
                (now, "Back to action"),
            ) {
                self.estimate = None;
                ui.ctx().request_discard("Return to the action");
            }
            return false;
        }
        if here.prices.is_some()
            && (button(
                ui,
                rect(row.right() - 594., row.top(), 126., row.height()),
                "Read prices",
                None,
            ) || key(ui, Key::E))
        {
            self.estimate = Some(false);
            ui.ctx().request_discard("Explain the money");
            return false;
        }
        if button(
            ui,
            row.with_min_x(row.right() - 160.),
            "Back to results",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let node = self.solution.plan().tree().node(here.id).unwrap();
        if let Some((d, pair)) = &here.prices
            && (button(
                ui,
                rect(row.right() - 458., row.top(), 146., row.height()),
                "Choose hand",
                Some(BLUE),
            ) || key(ui, Key::G))
        {
            self.grid = Some(Box::new(hands::GridView::new(d, *pair, wager(node))));
            ui.ctx()
                .request_discard("Choose an example at this decision");
            return false;
        }
        let choose_river = here.prices.is_none() && node.actor().is_some();
        if self.path.len() > 1
            && (button(
                ui,
                rect(row.right() - 302., row.top(), 132., row.height()),
                "Undo",
                None,
            ) || key(ui, Key::ArrowLeft))
        {
            self.path.pop();
            ui.ctx().request_discard("Undo the last move");
            return false;
        }
        if let Some(choice) = self.table(ui, row, area) {
            self.follow(choice);
            ui.ctx().request_discard("Follow this action");
        }
        if choose_river {
            let choose = rect(
                area.left() + area.width() * 0.435 + 28.,
                area.bottom() - 81.,
                area.width() * 0.565 - 49.,
                52.,
            );
            let map = choose.translate(vec2(0., -65.));
            if button(ui, map, "River report", Some(BLUE)) || key(ui, Key::R) {
                self.report = Some(self.compare_cards());
                ui.ctx().request_discard("Compare river cards");
                return false;
            }
            if button(ui, choose, "Choose river", Some(MINT)) || key(ui, Key::Enter) {
                self.picker = Some(river::Picker::default());
                ui.ctx().request_discard("Pick the river");
                return false;
            }
        }
        false
    }
}
