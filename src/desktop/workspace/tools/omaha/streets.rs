mod blinds;
mod breakdown;
mod comparison;
mod draft;
mod editor;
mod library;
mod locks;
mod menus;
mod methods;
mod play;
mod practice;
mod recipe;
mod setups;
mod sizes;
mod spots;
mod tournament;
mod training;
mod view;
mod wide;

use super::{
    Job,
    report::{cards, decimal},
};
use crate::desktop::paint::*;
use draft::{Draft, STREETS};
use editor::Command;
use eframe::egui::*;
use spots::{Origin, PRIZE_TARGET, Solved, Spot};
use std::sync::{Arc, atomic::Ordering};
use tournament::Tournament;
use view::Policy;
use wsolver::{
    equity::omaha::{parse_hand, postflop::Stop},
    pot_limit::Street,
};

pub(super) struct Panel {
    spot: Spot,
    job: Option<Job<Solved>>,
    meter: Arc<spots::Meter>,
    state: State,
    solved: Option<Box<(Spot, Solved)>>,
    editor: Option<Box<Draft>>,
    sizes: Option<Box<sizes::Study>>,
    setups: Option<setups::Browser>,
    editor_id: u64,
    browsing: bool,
    error: Option<String>,
    view: view::View,
    start_page: usize,
    explain: bool,
    rerun: Option<training::Training>,
    methods: Option<Box<methods::Sheet>>,
    group_example: bool,
    lock_example: Option<Box<locks::Lesson>>,
}

enum State {
    Start { keep_line: bool },
    Running { keep_line: bool },
    Stopped,
    Idle,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            spot: Spot::new(Street::Turn),
            state: State::Start { keep_line: false },
            solved: None,
            editor: None,
            sizes: None,
            setups: None,
            editor_id: 0,
            browsing: false,
            error: None,
            job: None,
            meter: Default::default(),
            view: Default::default(),
            start_page: 0,
            explain: false,
            rerun: None,
            methods: None,
            group_example: false,
            lock_example: None,
        }
    }
}

struct Measurement {
    status: &'static str,
    color: Color32,
    rounds: u32,
    score: String,
    gains: [f64; 2],
    unit: &'static str,
}

fn announce(ui: &Ui, area: Rect, text: impl Fn() -> String) {
    let status = ui.interact(
        area,
        ui.make_persistent_id("Omaha solve status"),
        Sense::hover(),
    );
    status.widget_info(|| WidgetInfo::labeled(Role::Status, true, text()));
    ui.ctx()
        .accesskit_node_builder(status.id, |n| n.set_live(accesskit::Live::Polite));
}

impl Policy<'_> {
    fn measure(self, s: &Spot) -> Measurement {
        let (stop, rounds, score, gains, unit) = match self {
            Policy::Chips(x) => {
                let z = x.solution();
                (
                    z.stopped,
                    z.iterations,
                    format!(
                        "Gap {}% of pot  ·  Goal {}%",
                        decimal(z.report.gap_pct, 4),
                        s.target
                    ),
                    z.report.seats.each_ref().map(|s| s.gain),
                    "chips",
                )
            }
            Policy::Prizes(x) => {
                let z = x.solution();
                (
                    z.stopped,
                    z.iterations,
                    format!(
                        "Mean gain {}  ·  Goal {PRIZE_TARGET}",
                        decimal(z.mean_gain, 6)
                    ),
                    z.report.seats.each_ref().map(|s| s.gain),
                    "prizes",
                )
            }
        };
        let (status, col) = match stop {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Provisional · round limit", GOLD),
            Stop::Deadline => ("Provisional · time limit", GOLD),
            Stop::Terminal => ("No betting", TEXT),
        };

        Measurement {
            status,
            color: col,
            rounds,
            score,
            gains,
            unit,
        }
    }
}

impl Solved {
    fn policy(&self, chips: bool) -> Policy<'_> {
        match &self.prizes {
            Some(prizes) if !chips => Policy::Prizes(prizes),
            _ => Policy::Chips(&self.chips),
        }
    }
}

impl Panel {
    fn study_busy(&self) -> Option<&'static str> {
        if self.lock_example.is_some() {
            Some("Return to the Omaha bluff example.")
        } else if self.rerun.is_some()
            || self.methods.is_some()
            || self.sizes.is_some()
            || self.editor.is_some()
            || self.browsing
            || self.setups.is_some()
        {
            Some("Return to your open Omaha setup without changing it.")
        } else if self.job.is_some() || self.group_example {
            Some("Return to the current Omaha solve.")
        } else if self.view.in_drill() {
            Some("Reopen your Omaha study where you left it.")
        } else {
            None
        }
    }

    pub fn menu_notice(&self) -> Option<&'static str> {
        self.study_busy().or_else(|| {
            matches!(self.state, State::Start { .. } if self.solved.is_some())
                .then_some("Return to the current Omaha solve.")
        })
    }

    pub fn open_locks(&mut self) {
        if self.menu_notice().is_none() {
            self.lock_example = Some(Box::default());
        }
    }

    pub fn bet_menu(&mut self) {
        if self.menu_notice().is_some() {
            return;
        }
        self.state = State::Idle;
        self.editor_id = self.editor_id.wrapping_add(1);
        self.editor = Some(Box::new(Draft::bet_menu()));
        self.error = None;
    }

    pub fn group_notice(&self) -> Option<&'static str> {
        self.study_busy().or_else(|| {
            self.solved
                .as_ref()
                .map(|_| "See the latest reached decision in your current Omaha game.")
        })
    }

    pub fn groups(&mut self) {
        if self.study_busy().is_some() {
            return;
        }
        if let Some((_, solved)) = self.solved.as_deref() {
            self.view.groups(solved, false);
            return;
        }
        let mut draft = Draft::wider_turn();
        draft.work = spots::Work::Turn;
        draft.rounds = "160".into();
        draft.training.order =
            wsolver::equity::omaha::postflop::navigation::UpdateOrder::Alternating;
        match draft.spot() {
            Ok((spot, _)) => {
                self.request(spot);
                self.group_example = true;
            }
            Err(e) => {
                self.error = Some(e);
                self.state = State::Idle;
            }
        }
    }

    pub fn size_notice(&self) -> Option<&'static str> {
        if self.lock_example.is_some() {
            Some("Return to the Omaha bluff example.")
        } else if self.methods.is_some() {
            Some("Reopen your Omaha method comparison.")
        } else if self.rerun.is_some() {
            Some("Finish choosing the training method first.")
        } else if self.sizes.is_some() {
            Some("Reopen your current Omaha bet comparison.")
        } else if self.job.is_some() {
            Some("Return to the active Omaha solve to finish or cancel it.")
        } else if self.editor.is_some() {
            Some("Keep your editor inputs and compare bets for this game.")
        } else {
            None
        }
    }

    pub fn compare_sizes(&mut self) {
        if self.lock_example.is_some()
            || self.rerun.is_some()
            || self.methods.is_some()
            || self.sizes.is_some()
            || self.job.is_some()
        {
            return;
        }
        if self.solved.is_none() && matches!(self.state, State::Start { .. }) {
            self.state = State::Idle;
        }
        let draft = self.editor.get_or_insert_with(|| Box::new(Draft::sizing()));
        match draft.spot() {
            Ok((spot, _)) => {
                self.error = None;
                self.sizes = Some(Box::new(sizes::Study::new(spot)));
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn browse(&mut self) {
        if self.lock_example.is_some() || self.methods.is_some() {
            return;
        }
        self.rerun = None;
        // A first visit via Find should not run the demo behind the library.
        if self.job.is_none() && self.solved.is_none() && matches!(self.state, State::Start { .. })
        {
            self.state = State::Idle;
        }
        self.sizes = None;
        self.browsing = true;
    }

    fn open_library(&mut self, ui: &mut Ui) {
        if self.job.is_some() {
            ui.disable();
            let round = self.meter.snapshot().rounds;
            let progress = if round == 0 {
                "Preparing the game".to_owned()
            } else {
                format!("Round {round} of {}", self.spot.rounds)
            };
            let note = "My setups will open when the solve finishes. You can go back and keep the solve running.";
            let wait = Modal::new(Id::unique("Omaha setups after solve"))
                .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
                .backdrop_color(Color32::from_black_alpha(176))
                .show(ui.ctx(), |ui| {
                    let (_, r) = ui.allocate_space(vec2(432., 169.));
                    let p = r.min;
                    let title = "Waiting for your Omaha solve";
                    heading(ui, p + vec2(0., 16.), title, 21., TEXT);
                    paragraph(ui, r.with_min_y(p.y + 48.), note, MUTED);
                    label(ui, p + vec2(0., 148.), &progress, 15., MINT);
                    readout(ui, r, "waiting", || format!("{title}. {note} {progress}."));
                    let back = rect(p.x + 264., p.y + 127., 168., 42.);
                    if button(ui, back, "Back to solve", Some(MINT)) {
                        ui.close();
                    }
                });
            if wait.should_close() {
                self.browsing = false;
                ui.ctx().request_discard("Keep the Omaha solve in view");
            }
            return;
        }
        self.browsing = false;
        self.editor.get_or_insert_with(|| {
            if self.spot.tournament.is_some() {
                Box::new(Draft::from(&Spot::new(Street::Turn)))
            } else {
                Box::new(Draft::from(&self.spot))
            }
        });
        self.setups = Some(setups::Browser::new());
    }

    fn request(&mut self, spot: Spot) {
        // A mix change in the prize lesson keeps the same public tree.
        let keep_line = matches!(self.state, State::Idle)
            && self.error.is_none()
            && self.spot.tournament.is_some()
            && spot.tournament.is_some();
        self.start(spot, keep_line);
    }

    fn start(&mut self, spot: Spot, keep_line: bool) {
        self.group_example = false;
        self.rerun = None;
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.spot = spot;
        self.error = None;
        self.state = State::Start { keep_line };
    }

    fn cancel(&mut self) {
        self.group_example = false;
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.editor = None;
        self.error = None;
        if let Some(game) = &self.solved {
            self.spot = game.0.clone();
            self.state = State::Idle;
        } else if !matches!(self.state, State::Idle) {
            self.state = State::Stopped;
        }
    }

    fn poll(&mut self, ui: &Ui) {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            // A new selection or cancellation supersedes even a queued answer.
            if let State::Running { keep_line } = self.state {
                self.state = State::Idle;
                let groups = std::mem::take(&mut self.group_example);
                match result {
                    Ok(x) => {
                        self.editor = None;
                        if !keep_line && self.spot.origin == Origin::Aces {
                            self.view = view::View::aces(ui, &x);
                        } else if !keep_line {
                            self.view = Default::default();
                        }
                        if groups {
                            self.view.groups(&x, true);
                        }
                        self.view.bluffs = x.bluffs;
                        self.start_page = 0;
                        self.solved = Some(Box::new((self.spot.clone(), x)));
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if let State::Start { keep_line } = self.state
            && self.job.is_none()
        {
            let spot = self.spot.clone();
            self.meter = Default::default();
            let meter = self.meter.clone();
            self.state =
                match Job::spawn(ui.ctx().clone(), move |cancel| spot.solve(cancel, &meter)) {
                    Ok(job) => {
                        self.job = Some(job);
                        State::Running { keep_line }
                    }
                    Err(e) => {
                        self.group_example = false;
                        self.error = Some(e);
                        State::Idle
                    }
                };
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Omaha explorer").max_rect(body));
        if let Some(example) = &mut self.lock_example {
            if !example.show(ui, body, gap) {
                self.lock_example = None;
                ui.ctx().request_discard("Return to Omaha game");
            }
            return;
        }
        self.poll(ui);
        if let Some(sheet) = &mut self.methods {
            match sheet.show(ui, body, gap, &self.spot) {
                methods::Action::Stay => return,
                methods::Action::Back => {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Change method")))
                }
                methods::Action::Use(next) => {
                    let mut spot = self.spot.clone();
                    spot.training = next;
                    self.start(spot, true);
                }
            }
            self.methods = None;
            ui.ctx().request_discard("Return to Omaha decision");
            return;
        }
        if let Some(choice) = &mut self.rerun {
            if let Some(run) = choice.dialog(ui.ctx(), Some(self.spot.work)) {
                let mut spot = self.spot.clone();
                spot.training = *choice;
                self.rerun = None;
                match run {
                    training::Choice::Apply => self.start(spot, true),
                    training::Choice::Discard => {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Change method")))
                    }
                    training::Choice::Compare => {
                        let prizes = spot.tournament.is_some() && !self.view.chips;
                        let hand = self
                            .solved
                            .as_deref()
                            .and_then(|(_, result)| methods::Decision::capture(&self.view, result));
                        self.methods =
                            Some(Box::new(methods::Sheet::new(ui.ctx(), spot, prizes, hand)));
                    }
                }
                ui.ctx().request_discard("Close Omaha re-solve");
                return;
            }
            ui.disable();
        }
        if self.job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.browsing {
            self.open_library(ui);
        }
        if let (Some(study), Some(draft)) = (&mut self.sizes, &self.editor) {
            match study.show(ui, body, gap, draft) {
                sizes::Action::Stay => return,
                sizes::Action::Back => {}
                sizes::Action::Use(next, solve) => {
                    self.editor = Some(next);
                    self.editor_id = self.editor_id.wrapping_add(1);
                    self.error = None;
                    if let Some(spot) = solve {
                        self.request(*spot);
                    }
                }
            }
            self.sizes = None;
            ui.ctx().request_discard("Return with an Omaha size");
            return;
        }
        if let Some(draft) = &mut self.editor {
            let progress = match self.state {
                State::Running { .. } => Some(self.meter.snapshot()),
                State::Start { .. } => Some(Default::default()),
                _ => None,
            };
            let retained = self.solved.as_deref().map(|(source, game)| {
                let last = game.policy(self.view.chips).measure(source);
                format!(
                    "Last result · {} ({}) · {} rounds · {} · {}",
                    source.title, last.unit, last.rounds, last.status, last.score
                )
            });
            if self.setups.is_some() {
                ui.disable();
            }
            let command = draft.edit(
                ui,
                body,
                gap,
                editor::Status {
                    progress,
                    retained: retained.as_deref(),
                    error: &mut self.error,
                    generation: self.editor_id,
                },
            );
            if let Some(browser) = &mut self.setups {
                match browser.show(ui.ctx(), draft) {
                    setups::Action::Stay => return,
                    setups::Action::Close => {}
                    setups::Action::Edit(next) => {
                        *draft = next;
                        self.error = None;
                        self.editor_id = self.editor_id.wrapping_add(1);
                    }
                }
                self.setups = None;
                ui.ctx().request_discard("Return to the Omaha editor");
                return;
            }
            match command {
                Command::Setups => {
                    self.setups = Some(setups::Browser::new());
                }
                Command::Compare(spot) => {
                    self.sizes = Some(Box::new(sizes::Study::new(*spot)));
                }
                Command::Solve(spot) => self.request(*spot),
                Command::Back => {
                    if draft.opening.is_some() {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("From blinds")));
                    }
                    self.cancel();
                }
                Command::Stay => return,
            }
            ui.ctx().request_discard("Edit Omaha game");
            return;
        }
        if let Some((source, game)) = self.solved.as_deref()
            && self.view.show_drill(ui, body, gap, source, game)
        {
            return;
        }
        let ready = matches!(self.state, State::Idle) && self.error.is_none();
        let menu = body.with_max_x(body.left() + (body.width() * 0.315).clamp(308., 390.));
        let desk = body.with_min_x(menu.right() + gap);
        panel(ui, menu);
        let r = menu.shrink(16.);
        let lesson = self.spot.tournament;
        let w = (r.width() - 12.) / 3.;
        if lesson.is_none()
            && ready
            && button(
                ui,
                rect(r.left(), r.top() - 4., w, 31.),
                "From blinds",
                None,
            )
        {
            self.editor = Some(Box::new(blinds::Opening::draft()));
            ui.ctx().request_discard("Start Omaha from blinds");
            return;
        }
        let (example, edit_width) = if lesson.is_none() {
            (rect(r.left() + w + 6., r.top() - 4., w + 10., 31.), w - 10.)
        } else {
            (rect(r.left(), r.top() - 4., r.width() - 132., 31.), 124.)
        };
        if lesson.is_some() && ready {
            if button(ui, example, "Why prizes?", None) {
                self.explain = true;
            }
            if self.explain {
                self.explain = tournament::explain(ui.ctx());
            }
        } else if lesson.is_none() && button(ui, example, "Prize example", Some(GOLD)) {
            self.request(Spot::tournament(Tournament::Weak40));
            ui.ctx().request_discard("Open tournament example");
            return;
        }
        if ready
            && button(
                ui,
                rect(r.right() - edit_width, r.top() - 4., edit_width, 31.),
                if lesson.is_some() {
                    "Edit in chips"
                } else {
                    "Edit game"
                },
                lesson.is_none().then_some(MINT),
            )
        {
            self.editor = Some(Box::new(Draft::from(&self.spot)));
            ui.ctx().request_discard("Open Omaha editor");
            return;
        }
        for (i, street) in STREETS.into_iter().enumerate() {
            let active = lesson.is_none()
                && self.spot.origin == Origin::Demo
                && street == self.spot.game.start;
            let title = if self.spot.origin != Origin::Demo {
                format!("{street:?} demo")
            } else {
                format!("{street:?}")
            };
            let row = rect(r.left() + i as f32 * (w + 6.), r.top() + 36., w, 34.);
            if button(ui, row, &title, active.then_some(BLUE)) && !active {
                self.request(Spot::new(street));
                ui.ctx().request_discard("Change Omaha example");
                return;
            }
        }
        if let Some((source, game)) = self.solved.as_deref().filter(|_| ready) {
            if let Some(example) = lesson
                && let Some(next) = example.controls(ui, r, &mut self.view.chips)
            {
                let mut spot = Spot::tournament(next);
                spot.training = source.training;
                self.request(spot);
                ui.ctx().request_discard("Change Omaha range");
                return;
            }
            let policy = game.policy(self.view.chips);
            if Self::setup(ui, r, source, Some(policy), &mut self.start_page) {
                self.rerun = Some(source.training);
                ui.ctx().request_discard("Choose another training method");
                return;
            }
            if lesson.is_none()
                && source.origin == Origin::Demo
                && button(
                    ui,
                    rect(r.right() - 141., r.bottom() - 141., 141., 30.),
                    "Ace blockers",
                    Some(BLUE),
                )
                && !practice::repeated(ui)
            {
                self.request(Spot::aces());
                ui.ctx()
                    .request_discard("Compare river calls with two aces");
                return;
            }
            if source.game.start == Street::Turn
                && source.hands == wide::HANDS
                && source.rounds < 160
                && game.chips.solution().stopped == Stop::Iterations
                && button(
                    ui,
                    rect(r.right() - 148., r.top() + 129., 148., 26.),
                    "Fresh 160-round solve…",
                    None,
                )
            {
                let mut draft = Draft::from(source);
                draft.rounds = "160".into();
                draft.work = spots::Work::Turn;
                self.editor = Some(Box::new(draft));
                ui.ctx().request_discard("Review a fresh turn solve");
                return;
            }
            self.view.show(ui, desk, gap, game);
            return;
        }
        Self::setup(ui, r, &self.spot, None, &mut self.start_page);
        panel(ui, desk);
        if ready {
            self.starting_game(ui, desk.shrink(30.));
            return;
        }
        let p = desk.min + vec2(28., 42.);
        let (title, detail) = match (&self.state, &self.error) {
            (_, Some(e)) => ("Could not solve this spot", e.as_str()),

            (State::Stopped, _) => (
                "Solve stopped",
                "Run this example again or choose a different street.",
            ),
            _ => (
                "Solving on this Mac…",
                "Checking legal hands and all remaining boards. You can switch tools.",
            ),
        };
        heading(ui, p, title, 22., TEXT);
        announce(ui, desk.with_max_y(p.y + 15.), || title.into());
        paragraph(
            ui,
            Rect::from_min_size(p + vec2(0., 26.), vec2(desk.width() - 56., 80.)),
            detail,
            MUTED,
        );
        if matches!(self.state, State::Running { .. }) && self.spot.tournament.is_none() {
            let progress = self.meter.snapshot();
            if progress.rounds > 0 {
                let line = progress.summary(&self.spot.rounds.to_string());
                let bar = rect(p.x, p.y + 63., desk.width() - 56., 40.);
                paragraph(ui, bar, &line, MINT);
                readout(ui, bar, "training update", || line.clone());
            }
        }
        let action = rect(p.x, p.y + 108., 128., 38.);
        if self.job.is_some() {
            if !matches!(self.state, State::Stopped) && button(ui, action, "Cancel", Some(GOLD)) {
                self.cancel();
                ui.ctx().request_discard("Stop Omaha solve");
            }
        } else if button(ui, action, "Solve again", Some(MINT)) {
            self.request(self.spot.clone());
            ui.ctx().request_discard("Retry Omaha");
        }
    }

    fn starting_game(&mut self, ui: &Ui, r: Rect) {
        let at = |x, y| r.min + vec2(x, y);
        heading(ui, at(0., 20.), "Choose a starting game", 24., TEXT);
        let board = chop_solver::cards::parse_board(&self.spot.board).expect("built-in board");
        cards(ui, at(0., 73.), 62., &board, &[]);
        let note = "Solve the example on the left, change its ranges with Edit game or open one of your saved games. Nothing runs until you choose a game.";
        paragraph(
            ui,
            Rect::from_min_size(at(0., 191.), vec2(r.width().min(455.), 90.)),
            note,
            TEXT,
        );
        readout(ui, r, "starting game", || {
            format!(
                "Choose a starting game. Board, {}. {note}",
                card_names(&board)
            )
        });
        if button(
            ui,
            Rect::from_min_size(at(0., 299.), vec2(162., 44.)),
            "Solve game",
            Some(MINT),
        ) {
            self.request(self.spot.clone());
            ui.ctx().request_discard("Solve displayed game");
        } else if button(
            ui,
            Rect::from_min_size(at(176., 299.), vec2(142., 44.)),
            "My setups",
            None,
        ) {
            self.browse();
            ui.ctx().request_discard("Reopen Omaha setups");
        }
    }

    fn setup(ui: &Ui, r: Rect, s: &Spot, game: Option<Policy<'_>>, page: &mut usize) -> bool {
        let custom = s.origin != Origin::Demo;
        let x = r.left();
        let extra = (r.height() - 520.).clamp(0., 160.);
        let p = |y: f32| pos2(x, r.top() + y);
        let title = if s.tournament.is_some() { 137. } else { 97. };
        heading(ui, p(title), s.title, 19., MINT);
        paragraph(
            ui,
            Rect::from_min_size(
                p(title + if custom { 13. } else { 18. }),
                vec2(r.width(), 68.),
            ),
            &s.lesson,
            TEXT,
        );
        right(
            ui,
            p(title) + vec2(r.width(), 0.),
            match (s.tournament, game) {
                (Some(_), Some(Policy::Chips(_))) => "Chip strategy",
                (Some(_), _) => "Regular ICM",
                _ => "No rake",
            },
            13.,
            MUTED,
        );
        if s.opening.is_some() {
            let detail = format!(
                "BB first · Min bet {} · Paid & net from flop",
                s.game.min_bet
            );
            label(ui, p(145.), &detail, 14., MUTED);
            readout(
                ui,
                r.with_min_y(p(title - 10.).y).with_max_y(p(155.).y),
                "live flop",
                || format!("{}. {}. {detail}", s.title, s.lesson),
            );
        } else if custom {
            label(
                ui,
                p(145.),
                format!("{} chips effective", s.game.stacks[0].min(s.game.stacks[1])),
                14.,
                MUTED,
            );
        }
        let top = if s.tournament.is_some() {
            244.
        } else if custom {
            170.
        } else {
            184.
        } + extra * 0.15;
        let [a, b] = s.game.stacks;
        let pages = s
            .blocked
            .iter()
            .map(|seat| seat.len().div_ceil(2))
            .max()
            .unwrap();
        let first = if pages > 1 {
            let y = p(top).y;
            if *page == 0 {
                heading(ui, pos2(x, y), "Inputs", 14., TEXT);
            } else if button(ui, rect(x, y - 13., 48., 26.), "Prev", None) {
                *page -= 1;
            }
            if *page + 1 < pages && button(ui, rect(x + 108., y - 13., 48., 26.), "Next", None) {
                *page += 1;
            }
            label(
                ui,
                pos2(x + 56., y),
                format!("{}/{}", *page + 1, pages),
                14.,
                TEXT,
            );
            2 * *page
        } else {
            let title = if s.tournament.is_some() {
                format!("{} chips effective", a.min(b))
            } else {
                "Start  ·  Stacks & hands".into()
            };
            heading(ui, p(top), title, 15., TEXT);
            0
        };
        right(
            ui,
            p(top) + vec2(r.width(), 0.),
            format!("Pot {} chips", s.game.pot),
            14.,
            GOLD,
        );
        let w = ((r.width() - 104.) / 8.).min(if custom { 24. } else { 31. });
        let stride = w * 1.36 + if custom { 25. } else { 13. };
        for (i, (seat, stack)) in [("OOP", a), ("IP", b)].into_iter().enumerate() {
            let at = p(top + 18. + i as f32 * stride);
            heading(ui, at + vec2(0., 7.), seat, 14., TEXT);
            label(ui, at + vec2(0., 25.), stack, 13., MUTED);
            let entries = s.hands[i].split(',').skip(first).take(2);
            if entries.clone().next().is_none() {
                label(ui, at + vec2(44., 16.), "No more hands", 13., MUTED);
            }
            for (j, h) in entries.enumerate() {
                let at = at + vec2(44. + j as f32 * (4. * w + 34.), 0.);
                let (name, weight) = h.split_once(':').unwrap_or((h, "1"));
                let hand = parse_hand(name.trim()).expect("validated holding");
                cards(ui, at, w, &hand, &[]);
                if custom {
                    let point = at + vec2(0., w * 1.36 + 10.);
                    if s.blocked[i][first + j] {
                        label(ui, point, "Blocked", 12., GOLD);
                    } else {
                        label(ui, point, format!("Weight {}", weight.trim()), 12., MUTED);
                    }
                }
            }
        }
        let rules = top + 2. * stride + 32. + extra * 0.1;
        if s.tournament.is_some() {
            heading(ui, p(rules), "OOP / IP / idle player", 15., TEXT);
            paragraph(
                ui,
                Rect::from_min_size(p(rules + 13.), vec2(r.width(), 64.)),
                "Start 40 / 40 / 20   ·   Paid 10 / 10 / 0\nPrizes by rank 60 / 40 / 0   ·   No bounties",
                MUTED,
            );
        } else if menus::several(&s.game) {
            let columns = [0., 0.203, 0.505, 0.807].map(|t| x + t * r.width());
            for (x, title) in columns.into_iter().zip(["Pot %", "OOP", "IP", "Raise"]) {
                heading(ui, pos2(x, p(rules).y), title, 14., TEXT);
            }
            let g = &s.game;
            let first = STREETS
                .iter()
                .position(|&street| street == g.start)
                .unwrap();
            let rows = STREETS
                .into_iter()
                .zip([&g.flop, &g.turn, &g.river])
                .skip(first);
            for (i, (street, round)) in rows.enumerate() {
                let y = p(rules + 22. + i as f32 * 17.).y;
                label(ui, pos2(x, y), format!("{street:?}"), 14., MUTED);
                for (x, m) in
                    columns[1..]
                        .iter()
                        .zip([&round.open[0], &round.open[1], &round.raise[0]])
                {
                    let text = if m.percent.is_empty() {
                        "Off".to_owned()
                    } else {
                        menus::percentages(&m.percent)
                    };
                    label(ui, pos2(*x, y), text, 14., TEXT);
                }
            }
            readout(
                ui,
                Rect::from_min_size(p(rules - 8.), vec2(r.width(), 74.)),
                "menu percentages",
                || {
                    format!(
                        "Percent of pot. OOP / IP followed by raises after calling. {}",
                        s.sizes
                    )
                },
            );
        } else {
            heading(
                ui,
                p(rules),
                if custom {
                    "Pot limit  ·  OOP then IP"
                } else {
                    "Pot limit  ·  Preset sizes only"
                },
                15.,
                TEXT,
            );
            paragraph(
                ui,
                Rect::from_min_size(p(rules + 14.), vec2(r.width(), 68.)),
                &s.sizes,
                MUTED,
            );
            label(
                ui,
                pos2(x, r.bottom() - 126.),
                if !custom && game.is_some() {
                    "2 hole + 3 board"
                } else {
                    "Use exactly 2 hole cards + 3 board cards."
                },
                14.,
                TEXT,
            );
        }
        let y = r.bottom() - 104.;
        ui.painter().hline(r.x_range(), y, Stroke::new(1., LINE));
        let method = s.training.summary();
        let change = if game.is_some() {
            let control = keyed_button(
                ui,
                rect(x, y + 3., r.width() - 74., 28.),
                &format!("{method}   ›"),
                None,
                "Change method",
            );
            control.widget_info(|| {
                WidgetInfo::labeled(Role::Button, control.enabled(), "Change method")
            });
            ui.ctx().accesskit_node_builder(control.id, |node| {
                node.set_description(format!(
                    "{method}. Re-solve from the starting ranges and return to this decision."
                ))
            });
            control
                .on_hover_text("Try another method on the same game. Keep this hand and line.")
                .clicked()
                && !practice::repeated(ui)
        } else {
            heading(ui, pos2(x, y + 17.), &method, 14., TEXT);
            readout(
                ui,
                rect(x, y + 4., r.width() - 74., 26.),
                "result method",
                || method.clone(),
            );
            false
        };
        right(
            ui,
            pos2(r.right(), y + 17.),
            if s.threads == 1 {
                "1 worker"
            } else {
                "2 workers"
            },
            13.,
            MUTED,
        );
        if let Some(policy) = game {
            let details = ui.make_persistent_id("solve details");
            ui.interact(r.with_min_y(y), details, Sense::hover()).on_hover_text(
                "Each gain is how much one player can improve against the other’s trained strategy. \
                 The chip gap is the mean gain divided by the starting pot. The prize goal uses the mean directly.",
            );
            let Measurement {
                status,
                color,
                rounds,
                score,
                gains,
                unit,
            } = policy.measure(s);
            announce(ui, r.with_min_y(y + 30.), || {
                format!("{status}. {rounds} rounds of {}. {score}", s.rounds)
            });
            heading(ui, pos2(x, y + 41.), status, 13., color);
            right(
                ui,
                pos2(r.right(), y + 41.),
                format!("{rounds}/{} rounds", s.rounds),
                13.,
                MUTED,
            );
            label(ui, pos2(x, y + 65.), score, 13., TEXT);
            let gains = gains.map(|n| decimal(n, if n < 0.01 { 6 } else { 4 }));
            label(
                ui,
                pos2(x, y + 89.),
                format!("Gains ({unit})   OOP {}   IP {}", gains[0], gains[1]),
                13.,
                MUTED,
            );
        } else {
            label(
                ui,
                pos2(x, y + 45.),
                format!("Up to {} rounds", s.rounds),
                14.,
                TEXT,
            );
            label(
                ui,
                pos2(x, y + 72.),
                if s.tournament.is_some() {
                    format!("Targets   {PRIZE_TARGET} prizes  ·  {}% pot", s.target)
                } else {
                    format!("Target gap {}% of pot", s.target)
                },
                14.,
                MUTED,
            );
        }
        change
    }
}
