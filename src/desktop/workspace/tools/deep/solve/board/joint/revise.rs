use super::*;

pub(super) struct Previous {
    answer: Box<Answer>,
    stop: Arc<AtomicBool>,
    tuning: Tuning,
}

impl Session {
    fn edit_solve(&mut self) {
        let Some(Ok(Phase::Prices(answer))) = self.result.take() else {
            return;
        };
        let setup = answer.edit().map(|game| Phase::Setup(Box::new(game)));
        self.previous = Some(Previous {
            answer,
            stop: std::mem::take(&mut self.stop),
            tuning: self.tuning,
        });
        self.progress = Arc::default();
        self.result = Some(setup);
    }

    fn restore(&mut self) {
        if let Some(p) = self.previous.take() {
            self.stop = p.stop;
            self.tuning = p.tuning;
            self.result = Some(Ok(Phase::Prices(p.answer)));
        }
    }

    pub(super) fn navigation(&mut self, ui: &Ui, head: Rect) -> Option<bool> {
        if matches!(self.result, Some(Ok(Phase::Prices(_)))) {
            if button(ui, head.with_max_x(head.left() + 170.), "Edit setup", None)
                || key(ui, Key::E)
            {
                self.edit_solve();
                ui.ctx()
                    .request_discard("Edit and keep the previous prices");
                return Some(false);
            }
        } else {
            heading(ui, head.left_center(), "Turn + river", 20., TEXT);
        }
        let label = self.return_label();
        if button(ui, head.with_min_x(head.right() - 158.), label, None) || key(ui, Key::Escape) {
            if self.previous.is_none() {
                return Some(true);
            }
            if self.result.is_some() {
                self.restore();
                ui.ctx().request_discard("Keep previous prices");
                return Some(false);
            }
            self.stop.store(true, Ordering::Relaxed);
        }
        if self.result.is_none()
            && let Some(reply) = self.job.poll(ui.ctx())
        {
            if self.stop.load(Ordering::Relaxed) {
                self.restore();
            } else {
                if matches!(reply, Ok(Phase::Prices(_))) {
                    self.previous = None;
                }
                self.result = Some(reply);
            }
            ui.ctx().request_discard("Refresh the turn header");
            return Some(false);
        }
        None
    }

    pub(super) fn return_label(&self) -> &'static str {
        if self.previous.is_none() {
            self.back
        } else if self.result.is_none() {
            "Stop and return"
        } else {
            "Keep previous"
        }
    }
}
