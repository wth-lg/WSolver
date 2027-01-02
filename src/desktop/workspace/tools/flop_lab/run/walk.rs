use super::*;
use crate::desktop::paint::right;
use wsolver::table::turn::flop::{Line, Stage};
mod choices;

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
        }
    }
    fn advance(&mut self, ctx: &Context, line: Line, label: String) {
        self.error = None;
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
        let at = line.node();
        let stage = line.stage();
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
            hand: display,
            pot,
            seats: order.map(|s| self.names[s]),
            stacks: order.map(|s| f64::from(chips.left[s] - committed[s]) / bb),
        };
        felt::table(ui, area.with_max_x(x), view);
        panel(ui, side);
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
                if let Some(c) = choices::deal(ui, a, line) {
                    let name = card_names(&[c]);
                    self.advance(ui.ctx(), line.deal(c).unwrap(), format!("Dealt {name}"));
                }
            }
            Stage::Choice => {
                let r = step.reading.as_ref().unwrap();
                let actor = self.names[who];
                let gap = self.fit.evaluation().gap() * 100. / f64::from(chips.pot);
                if let Some((i, name)) = choices::moves(ui, a, r, actor, display, gap) {
                    self.advance(
                        ui.ctx(),
                        line.choose(i).unwrap(),
                        format!("{actor}   ·   {name}"),
                    );
                }
            }
            Stage::Finished => {
                let pots = at.pots().unwrap();
                let title = if at.live_mask().count_ones() == 1 {
                    format!(
                        "{} wins",
                        self.names[at.live_mask().trailing_zeros() as usize]
                    )
                } else {
                    "Betting complete".to_owned()
                };
                heading(ui, row(0., 28.).left_center(), &title, 22., TEXT);
                let returned = pots.uncalled.map_or(0, |(_, v)| v);
                let note = format!(
                    "{:.2} bb in the pot. {:.2} bb returned uncalled.",
                    pots.total() as f64 / bb,
                    f64::from(returned) / bb
                );
                paragraph(ui, row(64., 94.), &note, MUTED);
                readout(ui, a, "betting ended", || format!("{title}. {note}"));
                if button(ui, a.with_min_y(a.bottom() - 44.), "Start over", Some(MINT))
                    || key(ui, Key::R)
                {
                    self.past.truncate(1);
                    ui.ctx().request_discard("Start from the flop");
                }
            }
        }
        false
    }
}
