use super::*;
mod accuracy;
mod compare;
mod history;
mod practice;
mod prices;
mod walk;
use crate::desktop::workspace::tools::deep::{GridChange, JointGrid, PracticeGroup};
use chop_solver::equity::combo_index;
use std::{sync::atomic::AtomicU32, time::Instant};
use wsolver::table::turn::{Progress, Reading, flop::Solution};

#[derive(Default)]
pub(super) struct Solve {
    stopping: bool,
    pick_method: bool,
    walk: Option<walk::Walk>,
    accuracy: bool,
    checkpoint: Option<usize>,
    grid: Option<JointGrid>,
    selected: Option<[u8; 2]>,
    prices: Option<prices::View>,
    drill: Option<practice::Set>,
    active: Option<Active>,
    result: Option<Output>,
    error: Option<String>,
}
struct Active {
    job: Job<Option<Output>>,
    stop: Arc<AtomicBool>,
    count: Arc<history::Live>,
    rounds: u32,
    at: Instant,
}
impl Drop for Active {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
struct Output {
    fit: Arc<Solution>,
    compare: compare::Panel,
    reading: Arc<Reading>,
    seconds: f32,
    trace: Vec<history::Sample>,
}
fn calculate(
    d: FlopStudy,
    p: Arc<Prepared>,
    count: Arc<history::Live>,
    stop: Arc<AtomicBool>,
) -> Result<Option<Output>, String> {
    let start = Instant::now();
    let pool = ThreadPoolBuilder::new()
        .num_threads(d.workers)
        .build()
        .map_err(|e| e.to_string())?;
    let options = d.options(p.start().chips().pot)?;
    let Some(game) = p.build(options.bytes, d.compact, &pool, &stop)? else {
        return Ok(None);
    };
    let mut trace = Vec::new();
    let pot = game.chips().pot;
    let advance = |v: Progress| count.advance(v, pot, start, &mut trace);
    let training = Instant::now();
    let Some(s) = (if d.compact {
        game.train_compact(options, &pool, &stop, advance)
    } else {
        game.train(options, &pool, &stop, advance)
    })?
    else {
        return Ok(None);
    };
    let compare = compare::Panel::new(s.method_score(training.elapsed()));
    let Some(reading) = s.read(0, &[], &pool, &stop)? else {
        return Ok(None);
    };
    Ok(Some(Output {
        fit: Arc::new(s),
        compare,
        reading: Arc::new(reading),
        trace,
        seconds: start.elapsed().as_secs_f32(),
    }))
}
impl Solve {
    pub(super) fn configurable(&self) -> bool {
        self.active.is_none() && self.result.is_none() && !self.pick_method && !self.stopping
    }
    pub(super) fn range_only(&self) -> bool {
        self.prices.as_ref().is_some_and(|p| p.range)
    }
    pub(super) fn browsing(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        d: &mut FlopStudy,
    ) -> bool {
        if let Some(hand) = self.selected {
            d.source.example = hand;
        }
        if let Some(path) = &mut self.walk {
            if path.show(ui, head, area) {
                self.walk = None;
                ui.ctx().request_discard("Close line");
            }
            return true;
        }
        if let Some(out) = &mut self.result
            && self.grid.is_none()
            && self.drill.is_none()
            && self.prices.is_none()
            && !self.accuracy
        {
            if out.compare.visible {
                out.compare.show(ui, head, area, d, &out.fit);
                return true;
            }
            if button(
                ui,
                rect(head.right() - 362., head.top(), 179., head.height()),
                "Compare methods",
                None,
            ) || key(ui, Key::C)
            {
                out.compare.visible = true;
                ui.ctx().request_discard("Compare flop methods");
                return true;
            }
            if button(
                ui,
                head.with_min_x(head.right() - 174.),
                "Explore line",
                None,
            ) || key(ui, Key::L)
            {
                self.walk = Some(walk::Walk::new(out, d));
                ui.ctx().request_discard("Explore betting history");
                return true;
            }
        }
        let Some(grid) = &mut self.grid else {
            return false;
        };
        if let Some(action) = grid.show(ui, head, area, &mut d.source.example) {
            match action {
                GridChange::Back => {}
                GridChange::Pick => self.selected = Some(d.source.example),
                GridChange::Practice(group) => {
                    if let Some(out) = &self.result {
                        self.drill = practice::Set::start(&out.reading, 0, Some(group));
                    }
                }
            }
            self.grid = None;
            ui.ctx().request_discard("Return from flop hands");
        }
        true
    }
    pub(super) fn practice_hand(&self) -> Option<[u8; 2]> {
        self.drill.as_ref().map(|v| v.hand())
    }
    pub(super) fn method(&mut self, ui: &mut Ui, a: Rect, d: &mut FlopStudy) -> bool {
        if !self.pick_method {
            return false;
        }
        if method::show(ui, a, d) {
            self.pick_method = false;
            ui.ctx().request_discard("Return from method choice");
        }
        true
    }
    pub(super) fn stop_rule(&mut self, ui: &mut Ui, a: Rect, d: &mut FlopStudy) -> bool {
        if !self.stopping {
            return false;
        }
        if stop::show(ui, a, d) {
            self.stopping = false;
            ui.ctx().request_discard("Close stop rule");
        }
        true
    }
    pub(super) fn settings(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        d: &mut FlopStudy,
        p: &Arc<Prepared>,
        resources: &mut bool,
    ) -> bool {
        let row = |y: f32, h: f32| rect(a.left(), a.bottom() - y, a.width(), h);
        let rounds = d.rounds;
        let name = d.goal_bp.map_or_else(
            || "Stop rule".into(),
            |v| format!("Goal   ·   {}", stop::display(v)),
        );
        if button(ui, row(175., 36.).with_min_x(a.right() - 141.), &name, None) || key(ui, Key::T) {
            self.stopping = true;
            ui.ctx().request_discard("Change duration");
        }
        heading(
            ui,
            row(166., 24.).left_center(),
            format!("Training rounds    ·    {rounds}"),
            16.,
            TEXT,
        );
        let w = (a.width() - 16.) / 3.;
        for (i, (r, name, k)) in [
            (8, "8  ·  Quick", Key::Num1),
            (32, "32  ·  Study", Key::Num2),
            (64, "64  ·  Deep", Key::Num3),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(a.left() + i as f32 * (w + 8.), a.bottom() - 133., w, 40.);
            if button(ui, b, name, (r == rounds).then_some(MINT)) || key(ui, k) {
                d.rounds = r;
                ui.ctx().request_discard("Change flop rounds");
            }
        }
        if let Some(e) = &self.error {
            paragraph(ui, row(88., 40.), e, CORAL);
        } else {
            let name = method::name(d.options(p.start().chips().pot).unwrap().method);
            let select = format!("Method   ·   {name}");
            if button(ui, row(88., 38.).with_max_x(a.left() + 177.), &select, None)
                || key(ui, Key::M)
            {
                self.pick_method = true;
                ui.ctx().request_discard("Choose a method");
            }
            crate::desktop::paint::right(
                ui,
                row(83., 27.).right_center(),
                format!(
                    "{}  ·  {} history",
                    resources::workers(d),
                    resources::precision(d)
                ),
                14.,
                MUTED,
            );
        }
        let foot = row(44., 44.);
        let x = a.left() + a.width() * 0.4;
        if button(ui, foot.with_max_x(x - 5.), "Change pot", None) || key(ui, Key::Escape) {
            self.error = None;
            return true;
        }
        if !resources::fits(d, p) {
            if button(ui, foot.with_min_x(x + 5.), "Adjust limit", Some(GOLD)) {
                *resources = true;
                ui.ctx().request_discard("Review the allowance");
            }
            return false;
        }
        if button(ui, foot.with_min_x(x + 5.), "Solve all three", Some(MINT)) || key(ui, Key::S) {
            self.error = None;
            let d = d.clone();
            let p = p.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let count = Arc::new(history::Live::default());
            let (flag, value) = (stop.clone(), count.clone());
            let job = Job::start(ui.ctx(), move || calculate(d, p, value, flag));
            self.active = Some(Active {
                job,
                stop,
                count,
                rounds,
                at: Instant::now(),
            });
            ui.ctx().request_discard("Solve the flop");
        }
        false
    }
    pub(super) fn show(&mut self, ui: &mut Ui, a: Rect, d: &FlopStudy, p: &Prepared) -> bool {
        if let Some(x) = &self.active
            && let Some(r) = x.job.poll(ui.ctx())
        {
            if !x.stop.load(Ordering::Relaxed) {
                match r {
                    Ok(v) => self.result = v,
                    Err(e) => self.error = Some(e),
                }
            }
            self.active = None;
        }
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let foot = a.with_min_y(a.bottom() - 44.);
        if let Some(x) = &self.active {
            let n = x.count.round.load(Ordering::Relaxed);
            let stopping = x.stop.load(Ordering::Relaxed);
            let status = if stopping {
                "Stopping safely…"
            } else if n == 0 {
                "Building the game"
            } else if n == x.rounds {
                "Pricing your hand"
            } else {
                "Solving all three streets"
            };
            let detail = format!(
                "{n} of {} rounds    ·    {:.1} s",
                x.rounds,
                x.at.elapsed().as_secs_f32()
            );
            heading(ui, row(0., 32.).left_center(), status, 22., TEXT);
            let track = row(68., 9.);
            ui.painter().rect_filled(track, 5, WELL);
            if n != 0 {
                ui.painter().rect_filled(
                    track.with_max_x(a.left() + a.width() * n as f32 / x.rounds as f32),
                    5,
                    MINT,
                );
            }
            label(ui, row(93., 24.).left_center(), &detail, 16., MINT);
            let note = "The solver tries different plays on all three streets. It keeps the turn and river hidden until each card is dealt.";
            let state = x.count.message(d.goal_bp);
            heading(ui, row(143., 24.).left_center(), &state, 16., TEXT);
            paragraph(ui, row(209., 100.), note, MUTED);
            readout(ui, a, "flop progress", || {
                format!("{status}. {detail}. {state}. {note}")
            });
            if !stopping && (button(ui, foot, "Stop and return", None) || key(ui, Key::Escape)) {
                x.stop.store(true, Ordering::Relaxed);
                ui.ctx().request_discard("Stop training");
            }
            return true;
        }
        let Some(out) = &self.result else {
            return false;
        };
        let s = &out.fit;
        let gap = 100. * s.evaluation().gap() / f64::from(s.game().chips().pot);
        if self.accuracy {
            if let Some(index) = &mut self.checkpoint {
                if history::show(ui, a, &out.trace, index, d.goal_bp) {
                    self.checkpoint = None;
                    ui.ctx().request_discard("Return to accuracy");
                }
                return true;
            }
            let roles = felt::roles(d, s.game().seats());
            let foot = a.with_min_y(a.bottom() - 44.);
            if button(ui, foot.with_max_x(a.center().x - 4.), "Gap history", None)
                || key(ui, Key::H)
            {
                self.checkpoint = Some(out.trace.len() - 1);
                ui.ctx().request_discard("Show measurements");
            }
            if accuracy::details(ui, a, s, roles) {
                self.accuracy = false;
                ui.ctx().request_discard("Return from replies");
            }
            return true;
        }
        if let Some(set) = &mut self.drill {
            if set.show(ui, a, &out.reading, gap) {
                self.drill = None;
                ui.ctx().request_discard("Leave flop practice");
            }
            return true;
        }
        if let Some(v) = &mut self.prices {
            if v.show(ui, a, &out.reading, gap) {
                self.prices = None;
                ui.ctx().request_discard("Return to flop");
            }
            return true;
        }
        let title = match p.budget() {
            b if b.complete => "All turns and rivers".to_owned(),
            b if b.turns == 1 => "One possible turn".to_owned(),
            b if b.turns == 2 => "Two possible turns".to_owned(),
            b => format!("{} possible turns", b.turns),
        };
        heading(ui, row(0., 27.).left_center(), &title, 22., TEXT);
        let mut caption = format!(
            "{}    ·    {} rounds    ·    {:.1} s",
            method::name(s.method()),
            s.rounds(),
            out.seconds
        );
        if let Some(bp) = d.goal_bp {
            let verdict = if s.evaluation().gap()
                <= f64::from(s.game().chips().pot) * f64::from(bp) / 10000.
            {
                "Goal met"
            } else {
                "Limit reached"
            };
            caption.push_str(&format!("    ·    {verdict} ({})", stop::display(bp)));
        }
        label(ui, row(41., 24.).left_center(), &caption, 15., MUTED);
        let [c, h] = d.source.example;
        let hand = out.reading.hand(combo_index(c, h) as u16);
        let mut note = String::new();
        if let Some(values) = hand {
            for (i, v) in values.iter().enumerate() {
                let card = row(88. + i as f32 * 68., 58.);
                ui.painter().rect_filled(card, 8, WELL);
                let color = if i == 0 { MINT } else { GOLD };
                let name = if i == 0 {
                    "Check".into()
                } else {
                    format!("Bet {} bb", v.add)
                };
                let rate = format!("{:.2}%", v.frequency * 100.);
                heading(ui, card.left_center() + vec2(14., 0.), &name, 17., TEXT);
                crate::desktop::paint::right(
                    ui,
                    card.right_center() - vec2(14., 0.),
                    &rate,
                    18.,
                    color,
                );
                note.push_str(&format!("{name} {rate}. "));
            }
        } else {
            note = "That hand never reaches this flop.".to_string();
            paragraph(ui, row(88., 120.), &note, MUTED);
        }
        let score = format!("Local gap   {gap:.5}% of the flop pot");
        if button(ui, row(220., 38.), &format!("{score}    ›"), None) || key(ui, Key::A) {
            self.accuracy = true;
            ui.ctx().request_discard("Show local best replies");
        }
        ui.painter().rect_filled(
            rect(a.left() + 7., a.top() + 231., 4., 16.),
            2,
            if gap > 1. { GOLD } else { MINT },
        );
        let why = "On average, this is what one player could gain by adapting perfectly to the other. A high gap means these frequencies can still move.";
        paragraph(ui, row(264., 78.), why, MUTED);
        let tools = foot.translate(vec2(0., -54.));
        if button(
            ui,
            tools.with_min_x(a.center().x + 5.),
            "Browse hands",
            None,
        ) || key(ui, Key::G)
        {
            self.grid = JointGrid::joint(
                &out.reading,
                d.source.board.to_vec(),
                felt::roles(d, s.game().seats())[0],
                d.source.example,
                |v| prices::name(v, false),
            );
            ui.ctx().request_discard("Browse all flop hands");
        } else if button(
            ui,
            tools.with_max_x(a.center().x - 5.),
            "Practice flop",
            None,
        ) || key(ui, Key::P)
        {
            self.drill = practice::Set::start(&out.reading, 0, None);
            ui.ctx().request_discard("Practice from this strategy");
        }
        readout(ui, a, "flop solved", || {
            format!("{title}. {caption}. {note}{score}. {why}")
        });
        if button(
            ui,
            foot.with_min_x(foot.center().x + 5.),
            "Compare moves",
            Some(MINT),
        ) || key(ui, Key::M)
        {
            self.prices = Some(prices::View::new(Some(d.source.example), "Back to flop"));
            ui.ctx().request_discard("Compare prices");
        } else if button(
            ui,
            foot.with_max_x(foot.center().x - 5.),
            "Back to settings",
            None,
        ) || key(ui, Key::Escape)
        {
            self.selected = None;
            self.result = None;
            ui.ctx().request_discard("Return to flop settings");
        }
        true
    }
}
