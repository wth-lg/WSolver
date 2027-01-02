use super::*;
use crate::desktop::paint::right;
use wsolver::table::turn::flop::{Line, Stage};
mod cards;
mod choices;
mod payouts;

struct Step {
    line: Line,
    reading: Option<Arc<Reading>>,
    label: String,
}
struct Pending {
    job: Job<Option<Step>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
pub(super) struct Walk {
    fit: Arc<Solution>,
    names: [&'static str; 2],
    hands: [Option<[u8; 2]>; 2],
    workers: usize,
    past: Vec<Step>,
    job: Option<Pending>,
    error: Option<String>,
    outcome: usize,
    chart: Option<cards::Cards>,
    grid: Option<JointGrid>,
    prices: Option<prices::View>,
    drill: Option<practice::Set>,
}
impl Walk {
    pub(super) fn new(out: &Output, d: &FlopStudy) -> Self {
        Self {
            fit: out.fit.clone(),
            names: felt::roles(d, out.fit.game().seats()),
            hands: [Some(d.source.example), None],
            workers: d.workers,
            past: vec![Step {
                line: out.fit.game().line(),
                reading: Some(out.reading.clone()),
                label: "Before any flop bets".into(),
            }],
            job: None,
            error: None,
            outcome: 1,
            grid: None,
            prices: None,
            drill: None,
            chart: None,
        }
    }
    fn advance(&mut self, ctx: &Context, line: Line, label: String) {
        self.error = None;
        self.outcome = 1;
        if line.stage() == Stage::Choice {
            let workers = self.workers;
            let stop = Arc::new(AtomicBool::new(false));
            let done = stop.clone();
            let fit = self.fit.clone();
            let job = Job::start(ctx, move || {
                let pool = ThreadPoolBuilder::new()
                    .num_threads(workers)
                    .build()
                    .map_err(|e| e.to_string())?;
                let reading = fit.read(line.node().index(), line.later(), &pool, &done)?;
                Ok(reading.map(|r| Step {
                    line,
                    reading: Some(Arc::new(r)),
                    label,
                }))
            });
            self.job = Some(Pending { job, stop });
        } else {
            self.past.push(Step {
                line,
                reading: None,
                label,
            });
        }
        ctx.request_discard("Follow the selected line");
    }
    fn poll(&mut self, ctx: &Context) {
        if let Some(j) = &self.job
            && let Some(r) = j.job.poll(ctx)
        {
            if !j.stop.load(Ordering::Relaxed) {
                match r {
                    Ok(Some(s)) => self.past.push(s),
                    Err(e) => self.error = Some(e),
                    _ => {}
                }
            }
            self.job = None;
        }
    }
    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect) -> bool {
        self.poll(ui.ctx());
        let step = self.past.last().unwrap();
        let line = &step.line;
        if let Some(view) = &mut self.chart {
            match view.show(ui, head, area, line) {
                cards::Pick::Back => {
                    self.chart = None;
                    ui.ctx().request_discard("Leave the card comparison");
                }
                cards::Pick::Stay => {}
                cards::Pick::Deal(c) => {
                    self.chart = None;
                    self.advance(
                        ui.ctx(),
                        line.deal(c).unwrap(),
                        format!("Dealt {}", card_names(&[c])),
                    );
                }
            }
            return false;
        }
        let at = line.node();
        let stage = line.stage();
        let x = area.left() + area.width() * 0.51;
        let side = area.with_min_x(x + 12.);
        let a = side.shrink(20.);
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let chips = self.fit.game().chips();
        let bb = f64::from(chips.blind);
        let committed = at.committed();
        let mut pot =
            (f64::from(chips.pot) + committed.iter().map(|&v| f64::from(v)).sum::<f64>()) / bb;
        let who = at.actor().unwrap_or(0);
        let order = [who, 1 - who];
        let hand = self.hands[who].filter(|h| !h.iter().any(|c| line.board().contains(c)));
        let display = hand.filter(|&[one, two]| {
            step.reading.as_ref().is_some_and(|r| {
                r.decision()
                    .hand(combo_index(one, two) as u16)
                    .is_some_and(|h| h.reach > 0.)
            })
        });
        if let Some(grid) = &mut self.grid {
            let r = step.reading.as_ref().unwrap();
            let mut choice = example(r, display);
            if let Some(action) = grid.show(ui, head, area, &mut choice) {
                match action {
                    GridChange::Back => {}
                    GridChange::Pick => self.hands[who] = Some(choice),
                    GridChange::Practice(group) => {
                        self.drill = practice::Set::start(r, 0, Some(group))
                    }
                }
                self.grid = None;
                ui.ctx().request_discard("Return to the active seat");
            }
            return false;
        }
        let title = match line.board().len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        };
        heading(ui, head.left_center(), title, 21., TEXT);
        label(
            ui,
            head.left_center() + vec2(100., 0.),
            &step.label,
            16.,
            MUTED,
        );
        let status = match stage {
            Stage::Choice => None,
            Stage::Turn => Some("Waiting for the turn"),
            Stage::River => Some("Waiting for the river"),
            Stage::Finished => {
                pot = at.pots().unwrap().total() as f64 / bb;
                Some("Betting complete")
            }
        };
        let view = felt::Felt {
            stage: status,
            board: line.board(),
            hand: if self.prices.as_ref().is_some_and(|p| p.range) {
                None
            } else {
                self.drill.as_ref().map(practice::Set::hand).or(display)
            },
            pot,
            seats: order.map(|s| self.names[s]),
            stacks: order.map(|s| f64::from(chips.left[s] - committed[s]) / bb),
        };
        felt::table(ui, area.with_max_x(x), view);
        panel(ui, side);
        if let Some(prices) = &mut self.prices {
            let r = step.reading.as_ref().unwrap();
            let gap = self.fit.evaluation().gap() * 100. / f64::from(chips.pot);
            if prices.show(ui, a, r, gap) {
                self.prices = None;
                ui.ctx().request_discard("Return to this decision");
            }
            return false;
        }
        if let Some(set) = &mut self.drill {
            let r = step.reading.as_ref().unwrap();
            let gap = self.fit.evaluation().gap() * 100. / f64::from(chips.pot);
            if set.show(ui, a, r, gap) {
                self.drill = None;
                ui.ctx().request_discard("Leave practice");
            }
            return false;
        }
        if let Some(j) = &self.job {
            let pending = j.stop.load(Ordering::Relaxed);
            let text = if pending {
                "Stopping…"
            } else {
                "Reading this decision…"
            };
            heading(ui, row(0., 28.).left_center(), text, 21., TEXT);
            readout(ui, a, "waiting for prices", || text.into());
            if !pending
                && (button(ui, a.with_min_y(a.bottom() - 44.), "Cancel move", None)
                    || key(ui, Key::Escape))
            {
                j.stop.store(true, Ordering::Relaxed);
                ui.ctx().request_discard("Cancel reading");
            }
            return false;
        }
        if button(ui, head.with_min_x(head.right() - 145.), "Exit line", None)
            || key(ui, Key::Escape)
        {
            return true;
        }
        if self.past.len() > 1
            && (button(
                ui,
                rect(head.right() - 300., head.top(), 145., head.height()),
                "Undo",
                None,
            ) || key(ui, Key::Backspace))
        {
            self.past.pop();
            self.error = None;
            ui.ctx().request_discard("Return to previous step");
            return false;
        }
        if let Some(note) = &self.error {
            paragraph(ui, row(0., 160.), note, CORAL);
            if button(ui, row(190., 42.), "Dismiss", None) {
                self.error = None;
            }
            return false;
        }
        match stage {
            Stage::Turn | Stage::River => {
                let name = if stage == Stage::Turn {
                    "Compare turns"
                } else {
                    "Compare rivers"
                };
                if at.board_len() == line.board().len() + 1
                    && (button(ui, rect(a.right() - 164., a.top(), 164., 39.), name, None)
                        || key(ui, Key::C))
                {
                    self.chart = Some(cards::Cards::start(ui.ctx(), self, line, hand));
                    ui.ctx().request_discard("Compare the next cards");
                } else if let Some(c) = choices::deal(ui, a, line, hand) {
                    let name = card_names(&[c]);
                    self.advance(ui.ctx(), line.deal(c).unwrap(), format!("Dealt {name}"));
                }
            }
            Stage::Choice => {
                let r = step.reading.as_ref().unwrap();
                let actor = self.names[who];
                let gap = self.fit.evaluation().gap() * 100. / f64::from(chips.pot);
                if r.decision().reach > 0. {
                    if button(
                        ui,
                        rect(head.right() - 466., head.top(), 156., head.height()),
                        "Compare moves",
                        None,
                    ) || key(ui, Key::M)
                    {
                        self.prices = Some(prices::View::new(display, "Back to line"));
                        ui.ctx().request_discard("Price this decision");
                        return false;
                    }
                    let spot = a.with_min_y(a.bottom() - 137.).with_max_y(a.bottom() - 96.);
                    if button(ui, spot.with_max_x(a.center().x - 4.), "Browse hands", None)
                        || key(ui, Key::G)
                    {
                        let choice = example(r, display);
                        let faces = at.choices().any(|(a, _)| a == wsolver::table::Action::Call);
                        self.grid =
                            JointGrid::joint(r, line.board().to_vec(), actor, choice, |v| {
                                prices::name(v, faces)
                            });
                        ui.ctx().request_discard("Browse the active seat");
                        return false;
                    }
                    if button(
                        ui,
                        spot.with_min_x(a.center().x + 4.),
                        "Practice here",
                        None,
                    ) || key(ui, Key::P)
                    {
                        self.drill = practice::Set::start(r, 0, None);
                        ui.ctx().request_discard("Practise the active seat");
                        return false;
                    }
                }
                if let Some((i, name)) = choices::moves(ui, a, r, actor, display, gap) {
                    self.advance(
                        ui.ctx(),
                        line.choose(i).unwrap(),
                        format!("{actor}   ·   {name}"),
                    );
                }
            }
            Stage::Finished => {
                if payouts::show(ui, a, line, chips, self.names, &mut self.outcome) {
                    self.past.truncate(1);
                    ui.ctx().request_discard("Start from the flop");
                }
            }
        }
        false
    }
}

fn example(r: &Reading, display: Option<[u8; 2]>) -> [u8; 2] {
    display.unwrap_or_else(|| {
        chop_solver::equity::combo_cards(
            r.decision()
                .hands
                .iter()
                .max_by(|a, b| a.reach.total_cmp(&b.reach))
                .unwrap()
                .combo as usize,
        )
    })
}
