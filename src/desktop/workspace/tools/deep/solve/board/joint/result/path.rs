use super::*;

enum Step {
    Prices,
    Deal(usize),
    Busy(Job<Reading>),
    End(String),
}

pub(super) struct Walk {
    step: Step,
    past: Vec<Reading>,
    pool: Arc<rayon::ThreadPool>,
    stop: Arc<AtomicBool>,
}

impl Walk {
    pub(super) fn new(stop: Arc<AtomicBool>, pool: rayon::ThreadPool) -> Self {
        Self {
            step: Step::Prices,
            past: Vec::new(),
            pool: Arc::new(pool),
            stop,
        }
    }
}

impl Answer {
    pub(super) fn advance(&mut self, ctx: &Context, index: usize, card: Option<Card>) {
        let node = self.solution.plan().tree().node(index).unwrap();
        self.walk.step = if node.actor().is_none() {
            let msg = if node.live_mask().count_ones() == 1 {
                let winner = self.info.seats[node.live_mask().trailing_zeros() as usize];
                format!("{winner} wins after a fold.")
            } else if card.is_none() {
                "The money is in. The last card runs out without further betting.".into()
            } else {
                "Showdown. Both players have finished betting.".into()
            };
            Step::End(msg)
        } else if node.board_len() == 5 && card.is_none() {
            Step::Deal(index)
        } else {
            let pool = self.walk.pool.clone();
            let stop = self.walk.stop.clone();
            let solution = self.solution.clone();
            Step::Busy(Job::start(ctx, move || {
                Ok(solution
                    .read(index, card, &pool, &stop)?
                    .ok_or("Stopped.")?)
            }))
        };
        ctx.request_discard("Move through the joint study");
    }

    pub(in super::super) fn navigate(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        if self.explaining {
            self.gap(ui, head, area);
            return true;
        }
        let step = &mut self.walk.step;
        if let Step::Busy(job) = step
            && let Some(out) = job.poll(ui.ctx())
        {
            *step = match out {
                Ok(reading) => {
                    self.walk
                        .past
                        .push(std::mem::replace(&mut self.reading, reading));
                    Step::Prices
                }
                Err(s) => Step::End(s),
            };
        }
        let prices = matches!(step, Step::Prices);
        if prices && self.walk.past.is_empty() {
            return false;
        }
        let slot = rect(head.left() + 183., head.top(), 154., head.height());
        if button(ui, slot, "Undo move", None) || key(ui, Key::Backspace) || key(ui, Key::Escape) {
            if prices && let Some(prev) = self.walk.past.pop() {
                self.reading = prev;
            }
            *step = Step::Prices;
            ui.ctx().request_discard("Undo a joint move");
            return true;
        }
        if prices {
            return false;
        }
        heading(ui, head.left_center(), "Turn + river", 20., TEXT);
        if let Step::Deal(i) = *step {
            let r = area.shrink(12.);
            heading(
                ui,
                r.left_top() + vec2(0., 12.),
                "Choose a river",
                20.,
                TEXT,
            );
            label(
                ui,
                r.left_top() + vec2(0., 43.),
                "Board and example cards are unavailable. All other rivers are already solved.",
                15.,
                MUTED,
            );
            let grid = r.with_min_y(r.top() + 76.);
            if let Some(c) =
                super::super::super::picker::select(ui, grid, &self.info.board, &self.info.hand)
            {
                self.advance(ui.ctx(), i, Some(c));
            }
        } else {
            self.info
                .top(ui, area.with_max_y(area.top() + 170.), Some(&self.reading));
            let note = match step {
                Step::End(s) => s.as_str(),
                _ => "Reading prices…",
            };
            let panel_box = area.with_min_y(area.top() + 185.);
            panel(ui, panel_box);
            paragraph(ui, panel_box.shrink(29.), note, TEXT);
            readout(ui, panel_box, "end joint", || note.to_string());
        }
        true
    }
}
