mod compare;
mod decision;
mod deck;
mod filter;
mod hands;
mod lock;
mod map;
mod methods;
mod practice;
mod runouts;
mod shortcut;
mod sizes;
mod street;
mod table;
pub(super) use shortcut::Calls;

use super::*;
use crate::desktop::fields;
use chop_solver::cards::{Card, card_name, parse_card};
use wsolver::{
    table::{Action, streets::Node},
    three::physical::{Analysis, Deck as CardsLeft, Outcome, Reading},
};

fn bb(ticks: u32) -> String {
    (f64::from(ticks) / 100.).to_string()
}

pub(super) fn frequency(p: f64) -> String {
    if p > 0. && p < 0.00001 {
        "<0.001%".into()
    } else if p < 1. && p > 0.99999 {
        ">99.999%".into()
    } else if p <= 0. || p >= 1. {
        format!("{:.0}%", p * 100.)
    } else {
        format!("{:.3}%", p * 100.)
    }
}

fn net_bb(v: f64) -> String {
    if v == 0. {
        "0.000".into()
    } else if v.abs() < 0.0005 {
        "≈ 0.000".into()
    } else if v.abs() >= 1e5 {
        format!("{v:+.2e}")
    } else {
        format!("{v:+.3}")
    }
}

struct Step {
    id: usize,
    board: Vec<Card>,
    label: String,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Origin<'a> {
    Study(&'a Study),
    Pair,
    River,
}

pub(super) enum Finish {
    Summary,
    Review(wsolver::three::physical::lock::Rule),
    Compare(wsolver::three::physical::lock::Rule),
}

pub(super) struct Walk {
    methods: Option<Box<methods::Page>>,
    sizes: Option<Box<sizes::Page>>,
    street: Option<street::Report>,
    report: Option<runouts::Report>,
    edit: Option<lock::Form>,
    lesson: bool,
    initial_hand: Option<usize>,
    map: Option<map::Chart>,
    quiz: Option<practice::Quiz>,
    hand: Option<hands::Picker>,
    history: Vec<Step>,
    result: Arc<Solution>,
    budget: usize,
    read: Option<Arc<Reading>>,
    job: Option<Job<Reading>>,
    error: Option<String>,
    card: String,
}

pub(super) struct Selected<'a> {
    pub node: usize,
    pub board: &'a [Card],
    pub analysis: &'a Analysis,
    pub names: Vec<String>,
}

impl Walk {
    pub(super) fn reviewing_sizes(&self) -> bool {
        self.sizes.is_some()
    }

    pub(super) fn editor_return(&self) -> &'static str {
        if self.reviewing_sizes() {
            "Review setup"
        } else if self.hand.is_some() {
            "Lock moves"
        } else {
            "Lock range"
        }
    }

    pub(super) fn selected(&self) -> Option<Selected<'_>> {
        let step = self.history.last()?;
        let Reading::Act(analysis) = self.read.as_deref()? else {
            return None;
        };
        let node = self.result.profile.game().tree().node(step.id)?;
        let names = node
            .choices()
            .map(|(a, c)| decision::name(a, node, c))
            .collect();
        Some(Selected {
            node: step.id,
            board: &step.board,
            analysis,
            names,
        })
    }

    pub fn new(
        ui: &Ui,
        result: &Arc<Solution>,
        budget: usize,
        initial_hand: Option<usize>,
    ) -> Self {
        Self::start(ui, result, budget, initial_hand, false)
    }

    pub(super) fn river_lesson(
        ui: &Ui,
        result: &Arc<Solution>,
        budget: usize,
        after: Arc<wsolver::three::physical::StreetReport>,
    ) -> Self {
        let mut view = Self::base(result, budget, None, false);
        let mut node = result.profile.game().tree().root();
        for (i, (seat, action)) in river::CHECKS
            .into_iter()
            .chain([(0, river::BET)])
            .enumerate()
        {
            if i == river::CHECKS.len() {
                // Anchor the grid on one possible river. The report still covers every river.
                let card = parse_card("Jc").unwrap();
                view.history
                    .push(deck::deal(view.history.last().unwrap(), card));
            }
            let child = node
                .play(seat, action)
                .expect("the lesson evaluated this line");
            view.history.push(Step {
                id: child.index(),
                board: view.history.last().unwrap().board.clone(),
                label: format!(
                    "Seat {}  ·  {}",
                    seat + 1,
                    decision::name(action, node, child)
                ),
            });
            node = child;
        }
        view.refresh(ui);
        view.street = Some(street::Report::suits(
            result,
            view.history.last().unwrap(),
            after,
        ));
        view
    }

    pub fn fold_lesson(ui: &Ui, result: &Arc<Solution>, budget: usize) -> Self {
        Self::start(ui, result, budget, None, true)
    }

    fn start(
        ui: &Ui,
        result: &Arc<Solution>,
        budget: usize,
        initial_hand: Option<usize>,
        guided: bool,
    ) -> Self {
        let mut w = Self::base(result, budget, initial_hand, guided);
        w.refresh(ui);
        w
    }

    pub(super) fn preview(
        result: &Arc<Solution>,
        budget: usize,
        root: &Arc<Reading>,
        index: usize,
    ) -> Self {
        let mut w = Self::base(result, budget, None, false);
        w.read = Some(root.clone());
        w.hand = Some(hands::Picker::at(index));
        w
    }

    fn base(
        result: &Arc<Solution>,
        budget: usize,
        initial_hand: Option<usize>,
        guided: bool,
    ) -> Self {
        let game = result.profile.game();
        let step = Step {
            id: 0,
            board: game.cards().start().to_owned(),
            label: "Start of hand".into(),
        };
        let mut history = vec![step];
        let root = game.tree().root();
        if guided
            && let Some((a, child)) = root.choices().find(|(a, c)| {
                *a == Action::RaiseTo(300)
                    && c.actor() == Some(1)
                    && c.choices().any(|(b, _)| b == Action::Fold)
            })
        {
            history.push(Step {
                id: child.index(),
                board: game.cards().start().to_vec(),
                label: format!("Seat 1  ·  {}", decision::name(a, root, child)),
            });
        }
        Self {
            lesson: history.len() > 1,
            street: None,
            sizes: None,
            methods: None,
            report: None,
            edit: None,
            initial_hand,
            map: None,
            quiz: None,
            hand: None,
            history,
            result: result.clone(),
            budget,
            job: None,
            read: None,
            error: None,
            card: String::new(),
        }
    }

    fn refresh(&mut self, ui: &Ui) {
        self.read = None;
        self.hand = None;
        self.quiz = None;
        self.map = None;
        self.card.clear();
        self.error = None;
        let p = self.history.last().unwrap();
        let (id, board) = (p.id, p.board.clone());
        let result = self.result.clone();
        let budget = self.budget;
        match Job::start(ui.ctx().clone(), move |cancel, _| {
            result
                .profile
                .read_with_workers(id, &board, result.workers, budget, cancel)
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
        ui.ctx().request_discard("Read a three-way decision");
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32, origin: Origin<'_>) -> Option<Finish> {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(value) => {
                    if let (Some(index), Reading::Act(a)) = (self.initial_hand.take(), &value) {
                        self.hand = a
                            .decision
                            .hands
                            .iter()
                            .position(|h| h.index == index)
                            .map(hands::Picker::at);
                    }
                    if std::mem::take(&mut self.lesson)
                        && let Reading::Act(a) = &value
                    {
                        let step = self.history.last().unwrap();
                        let node = self.result.profile.game().tree().node(step.id).unwrap();
                        self.edit = Some(lock::Form::lesson(node, step, a));
                        ui.ctx().request_discard("Show the suggested fold rate");
                    }
                    self.read = Some(Arc::new(value));
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(page) = &mut self.methods {
            let step = self.history.last().unwrap();
            let node = self.result.profile.game().tree().node(step.id).unwrap();
            if page.show(ui, r, gap, step, node) {
                self.methods = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Compare methods")));
                ui.ctx()
                    .request_discard("Back to the selected three-way decision");
            }
            return None;
        }
        if let (Some(page), Some(Reading::Act(a))) = (&mut self.sizes, self.read.as_deref()) {
            let step = self.history.last().unwrap();
            let node = self.result.profile.game().tree().node(step.id).unwrap();
            match page.show(ui, r, gap, step, node, a) {
                sizes::Exit::Stay => {}
                sizes::Exit::Review(rule) => return Some(Finish::Review(rule)),
                sizes::Exit::Back => {
                    self.sizes = None;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Compare sizes")));
                    ui.ctx().request_discard("Return to this seat");
                }
            }
            return None;
        }
        if let Some(page) = &mut self.street {
            let step = self.history.last().unwrap();
            match page.show(ui, r, &self.result, self.budget, &self.history) {
                street::Exit::Stay => {}
                street::Exit::Close => {
                    let source = street::name(page.before.board.len());
                    self.street = None;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(source)));
                    ui.ctx().request_discard("Return to the card picker");
                }
                street::Exit::Deal(c) => {
                    let dealt = page.dealt.is_some();
                    self.street = None;
                    if dealt {
                        // This card was already dealt. Reuse its action path, including
                        // any checks or bets that occurred after the deal.
                        let last = step.board.len() - 1;
                        let first = self.history.partition_point(|p| p.board.len() <= last);
                        self.history[first].label = format!("Dealt {}", card_name(c));
                        for s in &mut self.history[first..] {
                            s.board[last] = c;
                        }
                    } else {
                        self.history.push(deck::deal(step, c));
                    }
                    self.refresh(ui);
                }
            }
            return None;
        }
        if let Some(report) = &mut self.report {
            let step = self.history.last().unwrap();
            if report.show(
                ui,
                r,
                &self.result,
                &self.history,
                self.budget,
                "Back to result",
            ) {
                self.report = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(runouts::name(step))));
                ui.ctx().request_discard("Return to the all-in result");
            }
            return None;
        }
        if let Some(form) = &mut self.edit
            && let Some(Reading::Act(a)) = self.read.as_deref()
        {
            let step = self.history.last().unwrap();
            if let Some(done) = form.show(ui, r, gap, step, &self.result, a) {
                self.edit = None;
                let focus = if self.hand.is_some() {
                    "Lock moves"
                } else {
                    "Lock range"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                ui.ctx().request_discard("Return from lock editor");
                return match done {
                    lock::Exit::Cancel => None,
                    lock::Exit::Review(rule) => Some(Finish::Review(rule)),
                    lock::Exit::Compare(rule) => Some(Finish::Compare(rule)),
                };
            }
            return None;
        }
        if self.hand.is_none()
            && let (Some(chart), Some(Reading::Act(a))) = (&mut self.map, self.read.as_deref())
        {
            let step = self.history.last().unwrap();
            let node = self.result.profile.game().tree().node(step.id).unwrap();
            match chart.show(ui, r, gap, step, node, a) {
                map::View::Stay => {}
                map::View::Back => {
                    self.map = None;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Range map")));
                    ui.ctx().request_discard("Return to betting decisions");
                }
                map::View::Inspect(i) => {
                    self.hand = Some(hands::Picker::at(i));
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to map")));
                    ui.ctx().request_discard("Inspect an exact hand");
                }
            }
            return None;
        }
        let left = r.with_max_x(r.left() + (r.width() * 0.36).clamp(338., 420.));
        let right = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let current = self.history.last().unwrap();
        let game = self.result.profile.game();
        let node = game.tree().node(current.id).unwrap();
        let l = left.shrink(16.);
        let r = right.shrink(20.);
        let can_compare = matches!(origin, Origin::Study(_))
            && matches!(self.read.as_deref(), Some(Reading::Act(_)))
            && self.quiz.is_none()
            && self.hand.is_none();
        if table::paint(ui, l, game, node, current, can_compare)
            && let Origin::Study(source) = origin
        {
            self.methods = Some(Box::new(methods::Page::new(ui, source, &self.result)));
            ui.ctx().request_discard("Choose a second method");
            return None;
        }
        if matches!(self.read.as_deref(), Some(Reading::Act(_)))
            && self.quiz.is_none()
            && self.hand.is_none()
            && current.board.len() > game.cards().start().len()
        {
            let button_name = street::name(current.board.len() - 1);
            if button(
                ui,
                rect(l.right() - 151., l.top(), 151., 35.),
                button_name,
                Some(BLUE),
            ) {
                self.street = Some(street::Report::new(
                    ui,
                    &self.result,
                    current,
                    self.budget,
                    None,
                ));
                ui.ctx()
                    .request_discard("Repeat the same bets on a different card");
                return None;
            }
        }
        let y = l.bottom() - 39.;
        if button(
            ui,
            rect(l.left(), y, 108., 39.),
            match origin {
                Origin::Study(_) => "Summary",
                Origin::Pair => "Both boards",
                Origin::River => "Lesson",
            },
            None,
        ) {
            return Some(Finish::Summary);
        }
        if let Some(job) = &self.job {
            if button(
                ui,
                rect(l.right() - 125., y, 125., 39.),
                "Stop reading",
                None,
            ) {
                job.stop();
            }
        } else if self.history.len() > 1 {
            let back = button(ui, rect(l.right() - 93., y, 93., 39.), "Back", None);
            let restart = button(
                ui,
                rect(l.left() + 115., y, l.width() - 215., 39.),
                "Restart",
                None,
            );
            if restart || back {
                self.history
                    .truncate(if restart { 1 } else { self.history.len() - 1 });
                self.refresh(ui);
                return None;
            }
        }
        let next = match self.read.as_deref() {
            Some(Reading::Act(a)) => {
                if let Some(q) = &mut self.quiz {
                    match q.show(ui, r, node, a) {
                        practice::View::Range => {
                            self.quiz = None;
                            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Try a hand")));
                            ui.ctx().request_discard("Return to the range");
                        }
                        practice::View::Inspect(index) => {
                            self.quiz = None;
                            self.hand = Some(hands::Picker::at(index));
                            ui.ctx().request_discard("Review all hand values");
                        }
                        practice::View::Stay => {}
                    }
                    None
                } else if let Some(pick) = &mut self.hand {
                    if origin != Origin::River
                        && node.choices().len() > 1
                        && a.decision
                            .hands
                            .get(pick.index)
                            .is_some_and(|h| h.lock.is_none())
                        && button(
                            ui,
                            rect(r.right() - 267., r.top(), 128., 35.),
                            "Lock moves",
                            Some(GOLD),
                        )
                    {
                        self.edit = Some(lock::Form::new(node, current, a, Some(pick.index)));
                        ui.ctx().request_discard("Set action rates for this hand");
                    }
                    if pick.show(ui, r, node, a, self.map.is_some()) {
                        self.hand = None;
                        if let Some(chart) = &mut self.map {
                            chart.focus = true;
                        } else {
                            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("See hands")));
                        }
                        ui.ctx().request_discard("Return to the full range");
                    }
                    None
                } else {
                    if !a.decision.hands.is_empty()
                        && button(
                            ui,
                            rect(r.right() - 397., r.top(), 122., 35.),
                            "Range map",
                            None,
                        )
                    {
                        self.map = Some(map::Chart::new(a));
                        ui.ctx().request_discard("Show hand classes");
                    }
                    if a.decision.rates.is_some()
                        && node.choices().len() > 1
                        && practice::Quiz::available(a)
                        && button(
                            ui,
                            rect(r.right() - 265., r.top(), 127., 35.),
                            "Try a hand",
                            Some(MINT),
                        )
                    {
                        self.quiz = practice::Quiz::draw(a);
                        ui.ctx().request_discard("Practice at this decision");
                    }
                    if !a.decision.hands.is_empty()
                        && button(
                            ui,
                            rect(r.right() - 128., r.top(), 128., 35.),
                            "See hands",
                            Some(BLUE),
                        )
                    {
                        self.hand = Some(hands::Picker::default());
                        ui.ctx().request_discard("Inspect a hand");
                    }
                    if origin != Origin::River
                        && decision::can_lock(a, node)
                        && button(
                            ui,
                            rect(r.right() - 130., r.bottom() - 49., 130., 39.),
                            "Lock range",
                            Some(GOLD),
                        )
                    {
                        self.edit = Some(lock::Form::new(node, current, a, None));
                        ui.ctx()
                            .request_discard("Set rates on the rest of this range");
                    }
                    let sizes = matches!(origin, Origin::Study(_)) && sizes::available(a);
                    if let Origin::Study(source) = origin
                        && sizes
                        && button(
                            ui,
                            rect(r.right() - 274., r.bottom() - 49., 134., 39.),
                            "Compare sizes",
                            Some(BLUE),
                        )
                        && let Ok(review) = a.sizes()
                        && let Ok(menu) = wsolver::three::physical::sizing::Menu::from_game(
                            game,
                            current.id,
                            &current.board,
                        )
                    {
                        self.sizes = Some(Box::new(sizes::Page::new(
                            ui,
                            review,
                            menu,
                            source,
                            &self.result,
                        )));
                        ui.ctx().request_discard("Show local bet alternatives");
                    }
                    decision::show(ui, r, current, node, a, sizes)
                }
            }
            Some(Reading::Deal(cards)) => {
                if !cards.next.is_empty()
                    && node.actor().is_some()
                    && button(
                        ui,
                        rect(r.right() - 158., r.top(), 158., 37.),
                        street::name(current.board.len()),
                        Some(MINT),
                    )
                {
                    self.street = Some(street::Report::new(
                        ui,
                        &self.result,
                        current,
                        self.budget,
                        parse_card(self.card.trim()).ok(),
                    ));
                    ui.ctx().request_discard("Compare actions by next card");
                }
                deck::show(ui, r, current, cards, &mut self.card)
            }
            Some(Reading::End(out)) => {
                table::outcome(ui, r, game, node, out);
                if node.live_mask().count_ones() > 1
                    && node.board_len() < 5
                    && out.net.is_some()
                    && button(
                        ui,
                        rect(r.right() - 145., r.top(), 145., 39.),
                        runouts::name(current),
                        Some(MINT),
                    )
                {
                    self.report =
                        Some(runouts::Report::new(ui, &self.result, current, self.budget));
                    ui.ctx().request_discard("Price the remaining cards");
                }
                None
            }
            None => {
                let info = self.error.as_deref().unwrap_or("Reading this line…");
                paragraph(ui, r, info, MUTED);
                readout(ui, r, "loading", || info.to_string());
                if self.error.is_some()
                    && button(
                        ui,
                        rect(r.left(), r.top() + 92., 135., 39.),
                        "Retry reading",
                        Some(MINT),
                    )
                {
                    self.refresh(ui);
                }
                return None;
            }
        };
        if let Some(next) = next {
            self.history.push(next);
            self.refresh(ui);
        }
        None
    }
}
