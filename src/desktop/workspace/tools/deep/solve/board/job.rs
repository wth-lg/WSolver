use super::super::{Arc, AtomicBool, Builder, Duration, JoinHandle, Mutex, Ordering};
use super::*;
use wsolver::table::external::board::{Analysis, Fit, train};

pub(super) struct Study {
    pub fit: Arc<Fit>,
    pub prices: Analysis,
    pub why: Option<explain::Guide>,
    pub path: Option<history::Path>,
    pub hands: Option<super::hands::Chart>,
    pub drill: Option<super::drill::Round>,
    pub set: u32,
    pub checking: bool,
    pub report: Option<super::report::Check>,
    pub comparison: Option<super::compare::Pair>,
}

pub(super) enum Page {
    Pick,
    Busy(Job),
    Review(Box<Study>),
    Error(String),
    End(usize),
    Deal(super::next::Deal),
}

pub(super) struct Job {
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<String>>,
    thread: Option<JoinHandle<Result<Study, String>>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Page {
    pub(super) fn start(
        line: &Line,
        cards: [Card; 3],
        live: usize,
        budget: Budget,
        practice: bool,
    ) -> Self {
        match line.flop(cards, budget.sizes.levels(live), 20000) {
            Err(e) => Self::Error(e.into()),
            Ok(board) => Self::run(board, budget, practice),
        }
    }

    pub(super) fn run(board: Board, budget: Budget, practice: bool) -> Self {
        let (config, draws) = budget.settings(&board);
        Self::calculate(move |cancel, report| {
            let fit = train(Arc::new(board), config, cancel, |p| {
                report(format!(
                    "Training choices    ·    {} of {} batches",
                    p.batches, config.batches
                ));
            })?
            .ok_or("Study stopped.")?;
            report(
                if fit.policy().board().line().game().stacks.len() == 2 {
                    "Pricing all hands and board finishes"
                } else {
                    "Pricing choices with new deals"
                }
                .into(),
            );
            let mut study = Study::price(Arc::new(fit), 0, draws, cancel)?;
            if practice {
                if study.prices.range.complete() {
                    study.new_set(None);
                    return Ok(study);
                }
                report("Checking five practice hands before showing the prices".into());
                let set = study
                    .fit
                    .practice(0, 0, draws.clamp(1024, 8192), cancel)?
                    .ok_or("Practice stopped.")?;
                study.drill = Some(super::drill::Round::ready(set));
            }
            Ok(study)
        })
    }
    pub(super) fn calculate(
        work: impl FnOnce(&AtomicBool, &dyn Fn(String)) -> Result<Study, String> + Send + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new("Preparing possible hands".into()));
        let (cancel, msg) = (stop.clone(), status.clone());
        let result = Builder::new()
            .name("Board study".into())
            .spawn(move || work(&cancel, &|s| *msg.lock().unwrap() = s));
        match result {
            Err(e) => Self::Error(e.to_string()),
            Ok(thread) => Self::Busy(Job {
                stop,
                status,
                thread: Some(thread),
            }),
        }
    }
}

impl Study {
    pub(super) fn price(
        fit: Arc<Fit>,
        index: usize,
        draws: u32,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let prices = if fit.policy().board().line().game().stacks.len() == 2 {
            fit.price_all(index, stop)?
        } else {
            fit.analyze(index, 0, draws, stop)?
        }
        .ok_or("Pricing stopped.")?;
        Ok(Self {
            fit,
            prices,
            why: None,
            path: None,
            drill: None,
            set: 0,
            checking: false,
            report: None,
            comparison: None,
            hands: None,
        })
    }
}

impl Preview {
    pub(super) fn review(&mut self, ui: &Ui, head: Rect, area: Rect) {
        if let Page::Busy(job) = &mut self.page {
            if job.thread.as_ref().unwrap().is_finished() {
                let res = job.thread.take().unwrap().join();
                self.page = if job.stop.load(Ordering::Relaxed) {
                    self.undo()
                } else {
                    match res {
                        Ok(Ok(s)) => Page::Review(Box::new(s)),
                        Ok(Err(e)) => Page::Error(e),
                        Err(_) => Page::Error("The board calculation stopped.".into()),
                    }
                };
                ui.ctx().request_discard("Board calculation ended");
                return;
            }
            if button(ui, head.with_min_x(head.right() - 138.), "Cancel", None)
                || key(ui, Key::Escape)
            {
                job.stop.store(true, Ordering::Relaxed);
            }
            let what = if job.stop.load(Ordering::Relaxed) {
                "Stopping…"
            } else {
                "Solving on this Mac…"
            };
            heading(ui, head.left_center(), what, 19., TEXT);
            panel(ui, area);
            let msg = job.status.lock().unwrap().clone();
            let b = area.shrink(28.);
            heading(ui, b.min + vec2(0., 20.), &msg, 21., MINT);
            let note = "Earlier decisions stay fixed. Only this betting round allows new bets. Later cards are dealt to showdown.";
            paragraph(ui, b.with_min_y(b.top() + 58.), note, TEXT);
            readout(ui, b, "board work", || format!("{what} {msg}. {note}"));
            ui.ctx().request_repaint_after(Duration::from_millis(35));
            return;
        }
        if let Page::Review(study) = &mut self.page
            && let Some(guide) = &mut study.why
        {
            if guide.show(ui, head, area) {
                study.why = None;
                ui.ctx().request_discard("Return to the hand price");
            }
            return;
        }
        if let Page::Review(study) = &mut self.page
            && let Some(path) = &mut study.path
        {
            if let Some(choice) = path.show(ui, head, area) {
                match choice {
                    history::Choice::Practice => {
                        self.series = Some(super::mixed::Session::replay(study))
                    }
                    history::Choice::Export => {
                        self.file = Some(transfer::Export::new(
                            &self.source,
                            &self.past,
                            study,
                            self.hand,
                        ));
                    }
                    history::Choice::Back => study.path = None,
                    history::Choice::Replay(index) => {
                        // Reuse the original decision. Keep the deal that
                        // opened this street, even at its first decision.
                        self.past.truncate(index + 1);
                        self.streets.retain(|deal| deal.depth <= index);
                        self.page = Page::Review(Box::new(self.past.pop().unwrap()));
                    }
                }
                ui.ctx().request_discard("Show the selected decision");
            }
            return;
        }
        if let Page::Review(study) = &mut self.page
            && study.drill.is_some()
        {
            study.practice(ui, head, area);
            return;
        }
        if let Page::Review(study) = &mut self.page
            && study.checking
        {
            study.check(ui, head, area);
            return;
        }
        if let Page::Review(study) = &mut self.page
            && let Some(chart) = &mut study.hands
        {
            if let Some(change) = chart.show(
                ui,
                head,
                area,
                &mut self.hand,
                study.fit.policy(),
                &study.prices,
            ) {
                study.hands = None;
                if let super::hands::Change::Practice(group) = change {
                    study.new_set(Some(group));
                }
                ui.ctx().request_discard("Leave the hand grid");
            }
            return;
        }
        if let Page::Review(study) = &mut self.page
            && study.comparison.is_some()
        {
            study.compare(ui, head, area, self.hand);
            return;
        }
        if matches!(self.page, Page::Deal(_)) {
            self.reveal(ui, head, area);
            return;
        }
        let back = if self.past.is_empty() {
            "Edit flop"
        } else if self.on_first() {
            "Edit card"
        } else {
            "Undo move"
        };
        if button(ui, head.with_min_x(head.right() - 138.), back, None) || key(ui, Key::Escape) {
            self.page = self.undo();
            ui.ctx().request_discard("Review flop cards");
            return;
        }
        match &mut self.page {
            Page::Error(e) => {
                heading(ui, head.left_center(), "Try another board", 19., TEXT);
                panel(ui, area);
                paragraph(ui, area.shrink(24.), e.as_str(), CORAL);
                readout(ui, area, "board error", || e.clone());
            }
            Page::Review(study) => {
                if let Some(index) = study.show(ui, head, area, self.hand, &self.past) {
                    self.follow(index);
                    ui.ctx().request_discard("Play a priced action");
                }
            }
            Page::End(index) => {
                let index = *index;
                if self.past.last().unwrap().end(ui, head, area, index) {
                    self.page = Page::Deal(super::next::Deal {
                        depth: self.past.len(),
                        index,
                        card: None,
                    });
                    ui.ctx().request_discard("Reveal one more card");
                }
            }
            _ => {}
        }
    }
}
